use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{DEVICE_STATE_ACTIVE, IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eConsole};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};

fn enumerator() -> Option<IMMDeviceEnumerator> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()
    }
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
    set_muted(next).then_some(next)
}

#[cfg(test)]
mod tests {
    use super::*;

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
