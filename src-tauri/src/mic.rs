use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{DEVICE_STATE_ACTIVE, IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eConsole};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};

thread_local! {
    static ENUMERATOR: RefCell<Option<IMMDeviceEnumerator>> = const { RefCell::new(None) };
}

pub(crate) fn enumerator() -> Option<IMMDeviceEnumerator> {
    ENUMERATOR.with(|cached| {
        let mut cached = cached.borrow_mut();
        if cached.is_none() {
            *cached = unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()
            };
        }
        cached.clone()
    })
}

pub fn muted() -> Option<bool> {
    unsafe {
        let device = enumerator()?.GetDefaultAudioEndpoint(eCapture, eConsole).ok()?;
        let volume = device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok()?;
        volume.GetMute().ok().map(|mute| mute.as_bool())
    }
}

pub fn set_muted(mute: bool) -> bool {
    unsafe {
        let Some(devices) = enumerator().and_then(|e| e.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE).ok()) else {
            return false;
        };
        let count = devices.GetCount().unwrap_or(0);
        let mut any = false;
        for index in 0..count {
            if let Ok(device) = devices.Item(index)
                && let Ok(volume) = device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
                && volume.SetMute(mute, std::ptr::null()).is_ok()
            {
                any = true;
            }
        }
        any
    }
}

pub fn toggle() -> Option<bool> {
    let next = !muted()?;
    if !set_muted(next) {
        return None;
    }
    muted()
}

#[derive(Default)]
pub struct MicGate(AtomicU64);

impl MicGate {
    pub fn read(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }

    pub fn bump(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }

    pub fn current(&self, seen: u64) -> bool {
        self.read() == seen
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_makes_older_reads_stale() {
        let gate = MicGate::default();
        let seen = gate.read();
        assert!(gate.current(seen));
        gate.bump();
        assert!(!gate.current(seen));
        assert!(gate.current(gate.read()));
    }

    #[test]
    #[ignore]
    fn live_mic() {
        assert!(muted().is_some());
    }

    #[test]
    #[ignore]
    fn live_toggle_restores() {
        let before = muted().unwrap();
        assert_eq!(toggle(), Some(!before));
        assert_eq!(muted(), Some(!before));
        std::thread::sleep(std::time::Duration::from_secs(3));
        assert_eq!(toggle(), Some(before));
        assert_eq!(muted(), Some(before));
    }
}
