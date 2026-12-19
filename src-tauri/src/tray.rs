use serde::Serialize;
use std::path::{Path, PathBuf};

pub const MAX_ITEMS: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FileKind {
    Folder,
    Image,
    Video,
    Audio,
    Document,
    Archive,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayItem {
    pub path: String,
    pub name: String,
    pub folder: String,
    pub is_dir: bool,
    pub kind: FileKind,
}

pub fn tray_path() -> PathBuf {
    crate::config::app_data().join("taskbar").join("tray.json")
}

pub fn add(list: &[String], incoming: &[String]) -> Vec<String> {
    let mut result: Vec<String> = Vec::with_capacity(MAX_ITEMS);
    for path in incoming.iter().chain(list.iter()) {
        if result.len() == MAX_ITEMS {
            break;
        }
        if !result.contains(path) {
            result.push(path.clone());
        }
    }
    result
}

pub fn prune(list: &[String], exists: impl Fn(&str) -> bool) -> Vec<String> {
    list.iter().filter(|path| exists(path)).cloned().collect()
}

pub fn pruned(list: &[String], exists: impl Fn(&str) -> bool) -> Option<Vec<String>> {
    let kept = prune(list, exists);
    (kept.len() != list.len()).then_some(kept)
}

pub fn load(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

pub fn save(path: &Path, list: &[String]) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string(list) {
        let _ = std::fs::write(path, text);
    }
}

fn kind_of(extension: &str) -> FileKind {
    match extension {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "heic" => FileKind::Image,
        "mp4" | "mkv" | "mov" | "avi" | "webm" => FileKind::Video,
        "mp3" | "wav" | "ogg" | "flac" | "m4a" => FileKind::Audio,
        "pdf" | "doc" | "docx" | "txt" | "md" | "xls" | "xlsx" | "ppt" | "pptx" | "csv" => FileKind::Document,
        "zip" | "rar" | "7z" | "tar" | "gz" => FileKind::Archive,
        _ => FileKind::Other,
    }
}

pub fn describe(path: &str, is_dir: bool) -> TrayItem {
    let (folder, name) = path.rsplit_once(['\\', '/']).unwrap_or(("", path));
    let kind = if is_dir {
        FileKind::Folder
    } else {
        name.rsplit_once('.').map(|(_, ext)| kind_of(&ext.to_lowercase())).unwrap_or(FileKind::Other)
    };
    TrayItem { path: path.into(), name: name.into(), folder: folder.into(), is_dir, kind }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn newest_first() {
        assert_eq!(add(&paths(&["a"]), &paths(&["b", "c"])), paths(&["b", "c", "a"]));
    }

    #[test]
    fn dropping_again_moves_to_top() {
        assert_eq!(add(&paths(&["a", "b", "c"]), &paths(&["c"])), paths(&["c", "a", "b"]));
        assert_eq!(add(&[], &paths(&["x", "x"])), paths(&["x"]));
    }

    #[test]
    fn keeps_thirty_newest() {
        let incoming: Vec<String> = (0..35).map(|i| format!("f{i}")).collect();
        let list = add(&paths(&["old"]), &incoming);
        assert_eq!(list.len(), 30);
        assert_eq!(list[0], "f0");
        assert!(!list.contains(&"old".to_string()));
    }

    #[test]
    fn prunes_missing_paths() {
        assert_eq!(prune(&paths(&["a", "gone", "b"]), |p| p != "gone"), paths(&["a", "b"]));
    }

    #[test]
    fn reports_a_change_only_when_a_path_is_gone() {
        assert_eq!(pruned(&paths(&["a", "b"]), |_| true), None);
        assert_eq!(pruned(&paths(&["a", "gone", "b"]), |p| p != "gone"), Some(paths(&["a", "b"])));
    }

    #[test]
    fn save_and_load_round_trip() {
        let path = std::env::temp_dir().join(format!("tray-{}.json", std::process::id()));
        save(&path, &paths(&["C:\\x.png"]));
        assert_eq!(load(&path), paths(&["C:\\x.png"]));
        std::fs::write(&path, "nonsense").unwrap();
        assert!(load(&path).is_empty());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn describes_by_extension() {
        let item = describe("C:\\Users\\me\\Fotos\\print.PNG", false);
        assert_eq!((item.name.as_str(), item.folder.as_str()), ("print.PNG", "C:\\Users\\me\\Fotos"));
        assert!(matches!(item.kind, FileKind::Image));
        assert!(matches!(describe("C:\\a\\clip.mp4", false).kind, FileKind::Video));
        assert!(matches!(describe("C:\\a\\Pasta", true).kind, FileKind::Folder));
        assert!(matches!(describe("C:\\a\\x.weird", false).kind, FileKind::Other));
    }

    #[test]
    fn tray_lives_in_taskbar_folder() {
        assert!(tray_path().ends_with("taskbar\\tray.json"));
    }
}
