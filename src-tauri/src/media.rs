use serde::{Deserialize, Serialize};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};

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
    #[ignore]
    fn live_current_media() {
        println!("{:?}", current());
    }
}
