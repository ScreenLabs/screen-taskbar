const AUTO_INSTALL_AFTER_MS: i64 = 60 * 60_000;
const CHECK_EVERY_MS: i64 = 30 * 60_000;

pub fn auto_install_due(found_at_ms: i64, now_ms: i64, fullscreen: bool) -> bool {
    !fullscreen && now_ms - found_at_ms >= AUTO_INSTALL_AFTER_MS
}

pub fn check_due(last_check_ms: Option<i64>, now_ms: i64) -> bool {
    last_check_ms.is_none_or(|last| now_ms - last >= CHECK_EVERY_MS)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOUND: i64 = 1_000_000;

    #[test]
    fn auto_install_waits_an_hour() {
        assert!(!auto_install_due(FOUND, FOUND + 59 * 60_000, false));
        assert!(auto_install_due(FOUND, FOUND + 60 * 60_000, false));
    }

    #[test]
    fn auto_install_never_during_fullscreen() {
        assert!(!auto_install_due(FOUND, FOUND + 3 * 60 * 60_000, true));
    }

    #[test]
    fn check_every_half_hour() {
        assert!(check_due(None, FOUND));
        assert!(!check_due(Some(FOUND), FOUND + 29 * 60_000));
        assert!(check_due(Some(FOUND), FOUND + 30 * 60_000));
    }
}
