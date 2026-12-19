use serde::{Deserialize, Serialize};
use base64::Engine;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionMediaProperties, GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Storage::Streams::DataReader;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};

const TICKS_PER_MS: i64 = 10_000;
const UNIX_EPOCH_TICKS: i64 = 116_444_736_000_000_000;
const MAX_ART_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaDetails {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub app: String,
    pub playing: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub art: Option<String>,
    pub art_key: String,
    pub volume: Option<f32>,
}

pub type ArtCache = Option<(String, Option<String>)>;

pub fn app_name(aumid: &str) -> String {
    let last = aumid.rsplit('!').next().unwrap_or_default();
    let base = last.strip_suffix(".exe").unwrap_or(last);
    let mut chars = base.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

pub fn datetime_to_unix_ms(ticks: i64) -> i64 {
    (ticks - UNIX_EPOCH_TICKS) / TICKS_PER_MS
}

pub fn progress_ms(position_ms: u64, end_ms: u64, updated_ms: i64, now_ms: i64, playing: bool) -> u64 {
    let position = if playing { position_ms + (now_ms - updated_ms).max(0) as u64 } else { position_ms };
    if end_ms > 0 { position.min(end_ms) } else { position }
}

fn endpoint() -> Option<IAudioEndpointVolume> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let enumerator = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok()
    }
}

pub fn master_volume() -> Option<f32> {
    unsafe { endpoint()?.GetMasterVolumeLevelScalar().ok() }
}

pub fn set_master_volume(level: f32) -> bool {
    endpoint().is_some_and(|volume| unsafe { volume.SetMasterVolumeLevelScalar(level.clamp(0.0, 1.0), std::ptr::null()).is_ok() })
}

fn hstring(value: windows::core::Result<windows::core::HSTRING>) -> String {
    value.map(|v| String::from_utf16_lossy(&v)).unwrap_or_default()
}

fn read_art(properties: &GlobalSystemMediaTransportControlsSessionMediaProperties) -> Option<String> {
    let stream = properties.Thumbnail().ok()?.OpenReadAsync().ok()?.join().ok()?;
    let size = stream.Size().ok()?;
    if size == 0 || size > MAX_ART_BYTES {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0).ok()?).ok()?;
    reader.LoadAsync(size as u32).ok()?.join().ok()?;
    let mut bytes = vec![0u8; size as usize];
    reader.ReadBytes(&mut bytes).ok()?;
    let mime = if bytes.starts_with(&[0xFF, 0xD8]) { "image/jpeg" } else { "image/png" };
    Some(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

fn now_unix_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or_default()
}

pub fn details(cache: &mut ArtCache) -> Option<MediaDetails> {
    let session = session()?;
    let properties = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
    let title = hstring(properties.Title());
    if title.trim().is_empty() {
        return None;
    }
    let artist = hstring(properties.Artist());
    let playing = session
        .GetPlaybackInfo()
        .and_then(|info| info.PlaybackStatus())
        .is_ok_and(|status| status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);
    let (position_ms, duration_ms) = session
        .GetTimelineProperties()
        .ok()
        .map(|timeline| {
            let ms = |ticks: i64| (ticks / TICKS_PER_MS).max(0) as u64;
            let position = timeline.Position().map(|p| ms(p.duration)).unwrap_or_default();
            let end = timeline.EndTime().map(|e| ms(e.duration)).unwrap_or_default();
            let updated = timeline.LastUpdatedTime().map(|t| datetime_to_unix_ms(t.universal_time)).unwrap_or_else(|_| now_unix_ms());
            (progress_ms(position, end, updated, now_unix_ms(), playing), end)
        })
        .unwrap_or_default();
    let key = media_label(&title, &artist);
    let key_for_art = key.clone();
    let art = match cache {
        Some((cached, art)) if *cached == key => art.clone(),
        _ => {
            let art = read_art(&properties);
            *cache = Some((key, art.clone()));
            art
        }
    };
    let app = app_name(&hstring(session.SourceAppUserModelId()));
    Some(MediaDetails {
        album: hstring(properties.AlbumTitle()),
        app: app.clone(),
        title,
        artist,
        playing,
        position_ms,
        duration_ms,
        art,
        art_key: key_for_art,
        volume: master_volume(),
    })
}


#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfo {
    pub title: String,
    pub artist: String,
    pub label: String,
    pub playing: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaAction {
    Previous,
    Toggle,
    Next,
}

pub fn media_label(title: &str, artist: &str) -> String {
    let (title, artist) = (title.trim(), artist.trim());
    if artist.is_empty() { title.to_string() } else { format!("{title} — {artist}") }
}

fn session() -> Option<GlobalSystemMediaTransportControlsSession> {
    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().ok()?.join().ok()?;
    manager.GetCurrentSession().ok()
}

pub fn current() -> Option<MediaInfo> {
    let session = session()?;
    let properties = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
    let title = String::from_utf16_lossy(&properties.Title().ok()?);
    if title.trim().is_empty() {
        return None;
    }
    let artist = properties.Artist().map(|a| String::from_utf16_lossy(&a)).unwrap_or_default();
    let playing = session
        .GetPlaybackInfo()
        .and_then(|info| info.PlaybackStatus())
        .is_ok_and(|status| status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);
    Some(MediaInfo { label: media_label(&title, &artist), title, artist, playing })
}

pub fn control(action: MediaAction) -> bool {
    let Some(session) = session() else {
        return false;
    };
    let operation = match action {
        MediaAction::Previous => session.TrySkipPreviousAsync(),
        MediaAction::Toggle => session.TryTogglePlayPauseAsync(),
        MediaAction::Next => session.TrySkipNextAsync(),
    };
    operation.and_then(|op| op.join()).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_label_joins() {
        assert_eq!(media_label("Música", "Artista"), "Música — Artista");
    }

    #[test]
    fn media_label_title_only() {
        assert_eq!(media_label("Música", "  "), "Música");
    }

    #[test]
    fn app_name_from_aumid() {
        assert_eq!(app_name("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"), "Spotify");
        assert_eq!(app_name("chrome.exe"), "Chrome");
        assert_eq!(app_name(""), "");
    }

    #[test]
    #[ignore]
    fn live_master_volume() {
        let level = master_volume().unwrap();
        assert!(set_master_volume(level));
        assert!((master_volume().unwrap() - level).abs() < 0.01);
    }

    #[test]
    fn datetime_ticks_to_unix_ms() {
        assert_eq!(datetime_to_unix_ms(116_444_736_000_000_000 + 1_000 * 10_000), 1_000);
    }

    #[test]
    fn progress_extrapolates_while_playing() {
        assert_eq!(progress_ms(10_000, 200_000, 1_000, 6_000, true), 15_000);
        assert_eq!(progress_ms(10_000, 200_000, 1_000, 6_000, false), 10_000);
        assert_eq!(progress_ms(199_000, 200_000, 1_000, 9_000, true), 200_000);
        assert_eq!(progress_ms(10_000, 0, 1_000, 6_000, true), 15_000);
        assert_eq!(progress_ms(10_000, 200_000, 9_000, 6_000, true), 10_000);
    }

    #[test]
    #[ignore]
    fn live_media_details() {
        let details = details(&mut None).map(|d| (d.title, d.artist, d.album, d.app, d.position_ms, d.duration_ms, d.art.map(|a| a.len())));
        println!("{details:?}");
    }

    #[test]
    #[ignore]
    fn live_current_media() {
        println!("{:?}", current());
    }
}
