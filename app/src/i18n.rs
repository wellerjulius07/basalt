//! Spracheinstellungen (Deutsch / English) für Oberfläche, Menüs und Befehlspalette.
use crate::C;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    De,
    En,
}

impl Lang {
    pub fn parse(s: &str) -> Lang {
        let low = s.trim().to_lowercase();
        if low == "en" || low.starts_with("en-") || low.starts_with("en_") || low == "english" {
            Lang::En
        } else {
            Lang::De
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::De => "de",
            Lang::En => "en",
        }
    }
}

pub fn pick<'a>(lang: Lang, de: &'a str, en: &'a str) -> &'a str {
    match lang {
        Lang::De => de,
        Lang::En => en,
    }
}

pub fn layout_info(lang: Lang, idx: usize, de_name: &'static str, de_tip: &'static str) -> (&'static str, &'static str) {
    if lang == Lang::De {
        return (de_name, de_tip);
    }
    match idx {
        0 => ("Workbench", "Folders, note, and live graph side by side"),
        1 => ("Orbit", "The graph fills the window while the note floats above"),
        2 => ("Stack", "Each link opens the next column"),
        3 => ("Card Wall", "All notes as cards"),
        4 => ("Focus", "Just the text"),
        5 => ("Board", "Columns by folder or property with draggable cards"),
        6 => ("Timeline", "All notes by date, month by month"),
        7 => ("Calendar", "Month view; drag notes onto other days"),
        8 => ("Cosmos", "Your notes as stars around a black hole, in 3D"),
        _ => (de_name, de_tip),
    }
}

pub fn command_name(lang: Lang, c: C, de: &'static str) -> &'static str {
    if lang == Lang::De {
        return de;
    }
    match c {
        C::Layout(0) => "Layout: Workbench",
        C::Layout(1) => "Layout: Orbit",
        C::Layout(2) => "Layout: Stack",
        C::Layout(3) => "Layout: Card Wall",
        C::Layout(4) => "Layout: Focus",
        C::Layout(5) => "Layout: Board",
        C::Layout(6) => "Layout: Timeline",
        C::Layout(7) => "Layout: Calendar",
        C::Layout(8) => "Layout: Cosmos",
        C::Layout(_) => de,
        C::Switcher => "Quick open note",
        C::SearchAll => "Search all notes",
        C::NewNote => "New note",
        C::NewCanvas => "New canvas",
        C::Daily => "Open today's daily note",
        C::DailyPrev => "Previous daily note",
        C::DailyNext => "Next daily note",
        C::Graph => "Open graph",
        C::Random => "Open random note",
        C::Read => "Toggle write and read mode",
        C::Template => "Insert template",
        C::Props => "Edit properties",
        C::Slides => "Show as presentation",
        C::Find => "Find in note",
        C::Replace => "Replace in note",
        C::Rename => "Rename",
        C::Delete => "Delete note",
        C::Mark => "Toggle bookmark",
        C::Versions => "View earlier versions",
        C::Side => "Open side by side",
        C::Back => "Back",
        C::Forward => "Forward",
        C::CloseTab => "Close tab",
        C::Reopen => "Reopen closed tab",
        C::NextTab => "Next tab",
        C::PrevTab => "Previous tab",
        C::Save => "Save",
        C::Left => "Toggle left sidebar",
        C::Right => "Toggle right sidebar",
        C::Theme => "Toggle light or dark theme",
        C::Settings => "Settings",
        C::OpenVault => "Open another folder",
        C::Reveal => "Show folder in Explorer",
        C::Bold => "Text: Bold",
        C::Italic => "Text: Italic",
        C::Strike => "Text: Strikethrough",
        C::Mark2 => "Text: Highlight",
        C::Code => "Text: Code",
        C::Comment => "Text: Comment",
        C::Link => "Text: Web link",
        C::Check => "Line: Task",
        C::Bullet => "Line: Bullet list",
        C::Number => "Line: Numbered list",
        C::Quote => "Line: Quote",
        C::Head(1) => "Line: Heading 1",
        C::Head(2) => "Line: Heading 2",
        C::Head(3) => "Line: Heading 3",
        C::Head(_) => "Line: Remove heading",
        C::Callout => "Insert: Callout",
        C::CodeBlock => "Insert: Code block",
        C::Table => "Insert: Table",
        C::Rule => "Insert: Horizontal rule",
        C::LineUp => "Move line up",
        C::LineDown => "Move line down",
        C::LineDelete => "Delete line",
        C::Palette => "Show commands",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{COMMANDS, Cfg};
    use serde_json::json;

    #[test]
    fn lang_parses_and_round_trips_in_cfg() {
        for s in ["en", "EN", "en-US", "en_GB", "english"] {
            assert_eq!(Lang::parse(s), Lang::En, "{s}");
        }
        for s in ["", "de", "de-DE", "fr"] {
            assert_eq!(Lang::parse(s), Lang::De, "{s}");
        }
        assert_eq!(Lang::De.code(), "de");
        assert_eq!(Lang::En.code(), "en");
        assert_eq!(pick(Lang::De, "H", "E"), "H");
        assert_eq!(pick(Lang::En, "H", "E"), "E");

        assert_eq!(Cfg::read(&json!({})).lang, Lang::De);
        assert_eq!(Cfg::read(&json!({"app": {"lang": "en"}})).lang, Lang::En);
        assert_eq!(Cfg::read(&json!({"app": {"lang": "en-US"}})).lang, Lang::En);
    }

    #[test]
    fn all_commands_and_layouts_have_english_translations() {
        for (c, de, _) in COMMANDS {
            assert_eq!(command_name(Lang::De, *c, *de), *de);
            let en = command_name(Lang::En, *c, *de);
            assert!(!en.is_empty(), "{de}");
        }
        for i in 0..9 {
            let (name, tip) = layout_info(Lang::En, i, "de-n", "de-t");
            assert!(name != "de-n" && tip != "de-t", "layout {i}");
        }
    }
}
