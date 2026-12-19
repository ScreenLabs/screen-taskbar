use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, IAudioCaptureClient, IAudioClient, IMMDevice, WAVEFORMATEX, WAVEFORMATEXTENSIBLE,
    eConsole, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoTaskMemFree};
use windows::core::GUID;

const WAVE_FORMAT_PCM: u16 = 1;
const WAVE_FORMAT_IEEE_FLOAT: u16 = 3;
const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;
const SUBTYPE_IEEE_FLOAT: GUID = GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);
const SUBTYPE_PCM: GUID = GUID::from_u128(0x00000001_0000_0010_8000_00aa00389b71);
const BUFFER_HNS: i64 = 2_000_000;

#[derive(Clone, Copy)]
enum Sample {
    Float,
    Pcm16,
}

pub struct Capture {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    channels: usize,
    rate: u32,
    sample: Sample,
    device: Option<String>,
}

fn sample_kind(format: &WAVEFORMATEX) -> Option<Sample> {
    let tag = format.wFormatTag;
    let bits = format.wBitsPerSample;
    let float = tag == WAVE_FORMAT_IEEE_FLOAT;
    let pcm = tag == WAVE_FORMAT_PCM;
    let (float, pcm) = if tag == WAVE_FORMAT_EXTENSIBLE {
        let extensible = unsafe { &*(format as *const WAVEFORMATEX as *const WAVEFORMATEXTENSIBLE) };
        let sub = extensible.SubFormat;
        (sub == SUBTYPE_IEEE_FLOAT, sub == SUBTYPE_PCM)
    } else {
        (float, pcm)
    };
    match (float, pcm, bits) {
        (true, _, 32) => Some(Sample::Float),
        (_, true, 16) => Some(Sample::Pcm16),
        _ => None,
    }
}

fn default_device() -> Option<IMMDevice> {
    unsafe { crate::mic::enumerator()?.GetDefaultAudioEndpoint(eRender, eConsole).ok() }
}

fn id_of(device: &IMMDevice) -> Option<String> {
    unsafe {
        let id = device.GetId().ok()?;
        let text = id.to_string().ok();
        CoTaskMemFree(Some(id.0 as *const _));
        text
    }
}

impl Capture {
    pub fn open() -> Option<Capture> {
        unsafe {
            let device = default_device()?;
            let id = id_of(&device);
            let client = device.Activate::<IAudioClient>(CLSCTX_ALL, None).ok()?;
            let format = client.GetMixFormat().ok()?;
            let channels = (*format).nChannels as usize;
            let rate = (*format).nSamplesPerSec;
            let sample = sample_kind(&*format);
            let ready = sample.is_some()
                && channels > 0
                && client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, BUFFER_HNS, 0, format, None).is_ok();
            CoTaskMemFree(Some(format as *const _));
            if !ready {
                return None;
            }
            let capture = client.GetService::<IAudioCaptureClient>().ok()?;
            client.Start().ok()?;
            Some(Capture { client, capture, channels, rate, sample: sample?, device: id })
        }
    }

    pub fn is_default(&self) -> bool {
        self.device.is_some() && default_device().and_then(|device| id_of(&device)) == self.device
    }

    pub fn sample_rate(&self) -> u32 {
        self.rate
    }

    pub fn read(&mut self, into: &mut Vec<f32>) -> Result<(), ()> {
        unsafe {
            loop {
                let packet = self.capture.GetNextPacketSize().map_err(|_| ())?;
                if packet == 0 {
                    return Ok(());
                }
                let mut data: *mut u8 = std::ptr::null_mut();
                let mut frames = 0u32;
                let mut flags = 0u32;
                self.capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None).map_err(|_| ())?;
                let count = frames as usize;
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                    into.extend(std::iter::repeat_n(0.0, count));
                } else {
                    let values = count * self.channels;
                    match self.sample {
                        Sample::Float => {
                            let samples = std::slice::from_raw_parts(data as *const f32, values);
                            into.extend(samples.chunks(self.channels).map(|frame| frame.iter().sum::<f32>() / self.channels as f32));
                        }
                        Sample::Pcm16 => {
                            let samples = std::slice::from_raw_parts(data as *const i16, values);
                            into.extend(
                                samples.chunks(self.channels).map(|frame| frame.iter().map(|&v| v as f32 / 32768.0).sum::<f32>() / self.channels as f32),
                            );
                        }
                    }
                }
                self.capture.ReleaseBuffer(frames).map_err(|_| ())?;
            }
        }
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        unsafe {
            let _ = self.client.Stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn live_loopback() {
        let mut capture = Capture::open().expect("default output device");
        assert!(capture.sample_rate() > 0);
        assert!(capture.is_default());
        let mut samples = Vec::new();
        let started = std::time::Instant::now();
        while samples.is_empty() && started.elapsed() < std::time::Duration::from_secs(1) {
            capture.read(&mut samples).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        println!("samples {} rate {}", samples.len(), capture.sample_rate());
    }
}
