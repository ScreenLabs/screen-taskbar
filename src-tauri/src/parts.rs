use std::collections::BTreeMap;

pub const DEFAULTS: &[(&str, bool)] = &[
    ("orca.waiting", true),
    ("orca.waiting.word", true),
    ("orca.working", true),
    ("orca.working.word", true),
    ("orca.done", true),
    ("orca.done.word", true),
    ("screen.icon", true),
    ("screen.word", true),
    ("cpu", true),
    ("cpu.word", true),
    ("cpu.icon", false),
    ("ram", true),
    ("ram.word", true),
    ("ram.icon", false),
    ("ram.percent", false),
    ("gpu.word", true),
    ("gpu.icon", false),
    ("net.arrows", true),
    ("net.down", true),
    ("net.up", true),
    ("net.unit", true),
    ("media.note", true),
    ("media.title", true),
    ("media.buttons", true),
    ("obs.label", true),
    ("obs.time", true),
    ("tray.count", true),
];

fn default_of(id: &str) -> Option<bool> {
    DEFAULTS.iter().find(|(known, _)| *known == id).map(|(_, on)| *on)
}

pub fn clean(overrides: &BTreeMap<String, bool>) -> BTreeMap<String, bool> {
    overrides.iter().filter(|(id, on)| default_of(id).is_some_and(|default| default != **on)).map(|(id, on)| (id.clone(), *on)).collect()
}

pub fn merged(overrides: &BTreeMap<String, bool>) -> BTreeMap<String, bool> {
    DEFAULTS.iter().map(|(id, default)| (id.to_string(), overrides.get(*id).copied().unwrap_or(*default))).collect()
}

pub fn from_compact() -> BTreeMap<String, bool> {
    let mut parts: BTreeMap<String, bool> = DEFAULTS.iter().filter(|(id, _)| id.ends_with(".word")).map(|(id, _)| (id.to_string(), false)).collect();
    for id in ["cpu.icon", "ram.icon", "gpu.icon"] {
        parts.insert(id.to_string(), true);
    }
    for id in ["media.title", "net.unit"] {
        parts.insert(id.to_string(), false);
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(entries: &[(&str, bool)]) -> BTreeMap<String, bool> {
        entries.iter().map(|(id, on)| (id.to_string(), *on)).collect()
    }

    #[test]
    fn merged_fills_defaults() {
        let all = merged(&BTreeMap::new());
        assert_eq!(all.len(), 27);
        assert!(!all["ram.percent"]);
        assert!(!all["cpu.icon"]);
        assert!(all["screen.word"]);
        assert!(!merged(&map(&[("screen.word", false)]))["screen.word"]);
    }

    #[test]
    fn clean_drops_unknown_and_default_values() {
        assert_eq!(clean(&map(&[("screen.word", false), ("bogus", false), ("cpu", true)])), map(&[("screen.word", false)]));
    }

    #[test]
    fn compact_maps_to_parts() {
        let parts = from_compact();
        assert_eq!(parts.get("screen.word"), Some(&false));
        assert_eq!(parts.get("orca.working.word"), Some(&false));
        assert_eq!(parts.get("cpu.icon"), Some(&true));
        assert_eq!(parts.get("media.title"), Some(&false));
        assert_eq!(parts.get("net.unit"), Some(&false));
        assert_eq!(parts.get("net.arrows"), None);
        assert_eq!(clean(&parts), parts);
    }
}
