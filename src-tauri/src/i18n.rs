use crate::agents::NoticeKind;
use crate::config::Language;
use serde::Serialize;
use windows::Win32::Globalization::GetUserDefaultUILanguage;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    Pt,
    #[default]
    En,
}

const PRIMARY_LANGUAGE_MASK: u16 = 0x3ff;
const LANG_PORTUGUESE: u16 = 0x16;

pub fn from_langid(langid: u16) -> Lang {
    if langid & PRIMARY_LANGUAGE_MASK == LANG_PORTUGUESE { Lang::Pt } else { Lang::En }
}

pub fn system() -> Lang {
    from_langid(unsafe { GetUserDefaultUILanguage() })
}

pub fn resolve(setting: Language, system: Lang) -> Lang {
    match setting {
        Language::Auto => system,
        Language::Pt => Lang::Pt,
        Language::En => Lang::En,
    }
}

pub fn current(setting: Language) -> Lang {
    resolve(setting, system())
}

pub fn notice_title(lang: Lang, kind: NoticeKind, title: &str) -> String {
    let title = title.trim();
    let title = match (title.is_empty(), lang) {
        (false, _) => title,
        (true, Lang::Pt) => "Sem título",
        (true, Lang::En) => "Untitled",
    };
    let action = match (lang, kind) {
        (Lang::Pt, NoticeKind::Waiting) => "precisa de você",
        (Lang::Pt, NoticeKind::Done) => "terminou",
        (Lang::Pt, NoticeKind::Failed) => "falhou",
        (Lang::En, NoticeKind::Waiting) => "needs you",
        (Lang::En, NoticeKind::Done) => "finished",
        (Lang::En, NoticeKind::Failed) => "failed",
    };
    format!("{title} {action}")
}

pub fn pick_game(lang: Lang) -> &'static str {
    match lang {
        Lang::Pt => "Escolha o .exe do jogo",
        Lang::En => "Choose the game's .exe",
    }
}

pub fn menu_settings(lang: Lang) -> &'static str {
    match lang {
        Lang::Pt => "Configurações…",
        Lang::En => "Settings…",
    }
}

pub fn menu_quit(lang: Lang) -> &'static str {
    match lang {
        Lang::Pt => "Sair",
        Lang::En => "Quit",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portuguese_windows_is_pt() {
        assert_eq!(from_langid(0x0416), Lang::Pt);
        assert_eq!(from_langid(0x0816), Lang::Pt);
        assert_eq!(from_langid(0x0409), Lang::En);
        assert_eq!(from_langid(0x0C0A), Lang::En);
        assert_eq!(from_langid(0), Lang::En);
    }

    #[test]
    fn auto_follows_windows_and_a_choice_wins() {
        assert_eq!(resolve(Language::Auto, Lang::Pt), Lang::Pt);
        assert_eq!(resolve(Language::Auto, Lang::En), Lang::En);
        assert_eq!(resolve(Language::En, Lang::Pt), Lang::En);
        assert_eq!(resolve(Language::Pt, Lang::En), Lang::Pt);
        assert_eq!(current(Language::Pt), Lang::Pt);
        assert_eq!(current(Language::En), Lang::En);
        assert_eq!(current(Language::Auto), system());
    }

    #[test]
    fn notices_in_both_languages() {
        assert_eq!(notice_title(Lang::Pt, NoticeKind::Waiting, "Loja"), "Loja precisa de você");
        assert_eq!(notice_title(Lang::Pt, NoticeKind::Done, "Loja"), "Loja terminou");
        assert_eq!(notice_title(Lang::Pt, NoticeKind::Failed, "Loja"), "Loja falhou");
        assert_eq!(notice_title(Lang::En, NoticeKind::Waiting, "Loja"), "Loja needs you");
        assert_eq!(notice_title(Lang::En, NoticeKind::Done, "Loja"), "Loja finished");
        assert_eq!(notice_title(Lang::En, NoticeKind::Failed, "Loja"), "Loja failed");
    }

    #[test]
    fn untitled_chats_get_a_name() {
        assert_eq!(notice_title(Lang::Pt, NoticeKind::Waiting, " "), "Sem título precisa de você");
        assert_eq!(notice_title(Lang::En, NoticeKind::Waiting, ""), "Untitled needs you");
    }

    #[test]
    fn menu_in_both_languages() {
        assert_eq!((menu_settings(Lang::Pt), menu_quit(Lang::Pt)), ("Configurações…", "Sair"));
        assert_eq!((menu_settings(Lang::En), menu_quit(Lang::En)), ("Settings…", "Quit"));
    }

    #[test]
    fn lang_serializes_lowercase() {
        assert_eq!(serde_json::to_value(Lang::Pt).unwrap(), "pt");
        assert_eq!(serde_json::to_value(Lang::En).unwrap(), "en");
    }
}
