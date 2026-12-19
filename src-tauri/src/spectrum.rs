use rustfft::FftPlanner;
use rustfft::num_complex::Complex;
use std::time::{Duration, Instant};

pub const FFT_SIZE: usize = 1024;
pub const EDGES: [f32; 6] = [60.0, 250.0, 500.0, 2000.0, 6000.0, 16000.0];
const PEAK_FLOOR: f32 = 0.002;
const PEAK_DECAY: f32 = 0.995;
const ATTACK: f32 = 0.6;
const RELEASE: f32 = 0.15;
const RETRY: Duration = Duration::from_secs(2);
const GAP: Duration = Duration::from_millis(100);

pub fn bands(samples: &[f32], sample_rate: u32) -> [f32; 5] {
    let mut result = [0.0; 5];
    if samples.len() < FFT_SIZE || sample_rate == 0 {
        return result;
    }
    let window = &samples[samples.len() - FFT_SIZE..];
    let mut buffer: Vec<Complex<f32>> = window
        .iter()
        .enumerate()
        .map(|(i, sample)| {
            let hann = 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / (FFT_SIZE - 1) as f32).cos();
            Complex::new(sample * hann, 0.0)
        })
        .collect();
    FftPlanner::new().plan_fft_forward(FFT_SIZE).process(&mut buffer);
    let scale = 4.0 / FFT_SIZE as f32;
    let bin_hz = sample_rate as f32 / FFT_SIZE as f32;
    for (k, value) in buffer.iter().enumerate().take(FFT_SIZE / 2).skip(1) {
        let freq = k as f32 * bin_hz;
        let Some(band) = (0..5).find(|&b| freq >= EDGES[b] && freq < EDGES[b + 1]) else {
            continue;
        };
        result[band] = result[band].max(value.norm() * scale);
    }
    result
}

pub struct Smoother {
    peaks: [f32; 5],
    values: [f32; 5],
}

impl Default for Smoother {
    fn default() -> Self {
        Self { peaks: [PEAK_FLOOR; 5], values: [0.0; 5] }
    }
}

impl Smoother {
    pub fn step(&mut self, raw: [f32; 5]) -> [f32; 5] {
        for ((value, peak), sample) in self.values.iter_mut().zip(self.peaks.iter_mut()).zip(raw) {
            *peak = sample.max(*peak * PEAK_DECAY).max(PEAK_FLOOR);
            let target = (sample / *peak).clamp(0.0, 1.0);
            let rate = if target > *value { ATTACK } else { RELEASE };
            *value = (*value + (target - *value) * rate).clamp(0.0, 1.0);
        }
        self.values
    }
}

pub fn pad_gap(samples: &mut Vec<f32>, idle: Duration, frame: Duration, sample_rate: u32) {
    if idle >= GAP {
        samples.extend(std::iter::repeat_n(0.0, (sample_rate as f32 * frame.as_secs_f32()) as usize));
    }
}

pub fn retry_due(failed_at: Option<Instant>, now: Instant) -> bool {
    failed_at.is_none_or(|at| now.duration_since(at) >= RETRY)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(freq: f32, rate: u32) -> Vec<f32> {
        (0..FFT_SIZE).map(|i| (2.0 * std::f32::consts::PI * freq * i as f32 / rate as f32).sin()).collect()
    }

    fn loudest(values: [f32; 5]) -> usize {
        values.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap().0
    }

    #[test]
    fn a_gap_in_audio_brings_bars_down() {
        let mut samples = sine(100.0, 48000);
        let mut smoother = Smoother::default();
        for _ in 0..10 {
            smoother.step(bands(&samples, 48000));
        }
        let mut values = [1.0; 5];
        for _ in 0..40 {
            pad_gap(&mut samples, Duration::from_millis(200), Duration::from_millis(33), 48000);
            if samples.len() > FFT_SIZE * 2 {
                samples.drain(..samples.len() - FFT_SIZE);
            }
            values = smoother.step(bands(&samples, 48000));
        }
        assert!(values[0] < 0.1, "{values:?}");
    }

    #[test]
    fn short_gaps_are_not_padded() {
        let mut samples = vec![0.5; 10];
        pad_gap(&mut samples, Duration::from_millis(50), Duration::from_millis(33), 48000);
        assert_eq!(samples.len(), 10);
    }

    #[test]
    fn bass_lands_in_first_band() {
        assert_eq!(loudest(bands(&sine(120.0, 48_000), 48_000)), 0);
    }

    #[test]
    fn treble_lands_in_fourth_band() {
        assert_eq!(loudest(bands(&sine(4_000.0, 48_000), 48_000)), 3);
    }

    #[test]
    fn silence_and_short_input_are_flat() {
        assert_eq!(bands(&vec![0.0; FFT_SIZE], 48_000), [0.0; 5]);
        assert_eq!(bands(&[0.5; 10], 48_000), [0.0; 5]);
    }

    #[test]
    fn smoother_rises_fast_and_falls_slow() {
        let mut smoother = Smoother::default();
        let up = smoother.step([1.0, 0.0, 0.0, 0.0, 0.0]);
        assert!(up[0] >= 0.6);
        let down = smoother.step([0.0; 5]);
        assert!(down[0] > 0.4 && down[0] < up[0]);
        assert!(down.iter().all(|v| (0.0..=1.0).contains(v)));
    }

    #[test]
    fn quiet_bands_still_move() {
        let mut smoother = Smoother::default();
        let mut values = [0.0; 5];
        for _ in 0..10 {
            values = smoother.step([0.5, 0.01, 0.008, 0.005, 0.003]);
        }
        assert!(values.iter().all(|v| *v > 0.5), "{values:?}");
    }

    #[test]
    fn retry_waits_two_seconds() {
        let now = Instant::now();
        assert!(retry_due(None, now));
        assert!(!retry_due(Some(now), now + Duration::from_millis(1_500)));
        assert!(retry_due(Some(now), now + Duration::from_secs(2)));
    }
}
