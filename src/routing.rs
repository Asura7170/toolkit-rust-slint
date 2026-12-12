use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use crate::library::{Library, LibraryProvider};
use crate::settings::Keywords;
use crate::{calculator, colors, emoji, timer};

/// A typed Bar mode, reached by its keyword followed by a space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Calculator,
    Emoji,
    Color,
    Clipboard,
    Timer,
    Capture,
}

/// What a Bar row represents. Later tickets replace the stub rows with real providers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    AskAi,
    Calculator,
    Program,
    Favorite,
    Download,
    Color,
    Duration,
    Emoji,
    Clipboard,
    Capture,
}

/// Where opening a Bar row leads.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum LaunchTarget {
    /// A program, shortcut or downloaded file opened through the shell.
    Path(PathBuf),
    /// A website opened in the default browser.
    Url(String),
    /// A packaged app launched through its Application User Model ID.
    AppId(String),
}

/// Where to extract a row icon from.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum IconSource {
    File(PathBuf),
    AppId(String),
}

/// What Enter does on a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowAction {
    /// Copies the text to the Clipboard and keeps the Bar open.
    Copy(String),
    /// Opens the target, records it in Recents and hides the Bar.
    Open(LaunchTarget),
    /// Inserts the text into the foreground app, or copies it if that fails.
    Insert(String),
    /// Starts a Timer for the given number of seconds.
    StartTimer(u64),
    /// Starts the color picker: click copies the pixel HEX.
    PickColor,
    /// Re-copies the Clipboard entry at this newest-first index.
    RecopyClipboard(usize),
    /// Reopens the Capture Popup for the Capture at this newest-first index.
    ReopenCapture(usize),
    /// Not wired yet; ticket 04 plugs in the real action.
    Stub,
}

/// One selectable row in the Bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub kind: RowKind,
    pub title: String,
    pub subtitle: String,
    pub action: RowAction,
    /// The color a Color row shows as a swatch.
    pub swatch: Option<(u8, u8, u8)>,
    /// Where the row icon comes from, when it has one.
    pub icon: Option<IconSource>,
}

impl Row {
    pub fn new(kind: RowKind, title: impl Into<String>, subtitle: &str, action: RowAction) -> Self {
        Self {
            kind,
            title: title.into(),
            subtitle: subtitle.to_string(),
            action,
            swatch: None,
            icon: None,
        }
    }

    pub fn with_swatch(mut self, rgb: (u8, u8, u8)) -> Self {
        self.swatch = Some(rgb);
        self
    }
}

/// A pluggable source of Bar rows. The real program and Favorite sources
/// arrive in tickets 03 and 04; the seam already ranks them.
pub trait ResultProvider {
    /// The typed Bar mode this provider answers, if any.
    fn mode(&self) -> Option<Mode> {
        None
    }

    /// The row this provider wants to lead with, or `None`.
    fn leading(&self, query: &str) -> Option<Row>;

    /// Further matching rows, already ranked by the provider.
    fn matches(&self, _query: &str) -> Vec<Row> {
        Vec::new()
    }

    /// Rows while this provider's mode is active; global results are suppressed.
    fn mode_rows(&self, _query: &str) -> Vec<Row> {
        Vec::new()
    }

    /// Rows the empty Bar lists before anything is typed.
    fn idle(&self) -> Vec<Row> {
        Vec::new()
    }
}

/// Program inventory hook (ticket 03): a query that starts a program name leads with it.
#[derive(Clone, Debug, Default)]
pub struct Programs {
    pub names: Vec<String>,
}

impl ResultProvider for Programs {
    fn leading(&self, query: &str) -> Option<Row> {
        name_prefix(&self.names, query)
            .map(|name| Row::new(RowKind::Program, name, "Program", RowAction::Stub))
    }
}

/// Favorite inventory hook (ticket 03): a query that starts a Favorite name leads with it.
#[derive(Clone, Debug, Default)]
pub struct Favorites {
    pub names: Vec<String>,
}

impl ResultProvider for Favorites {
    fn leading(&self, query: &str) -> Option<Row> {
        name_prefix(&self.names, query)
            .map(|name| Row::new(RowKind::Favorite, name, "Favorite", RowAction::Stub))
    }
}

/// Color lookup: hex values lead globally; the Color mode also finds names.
pub struct Colors;

impl ResultProvider for Colors {
    fn mode(&self) -> Option<Mode> {
        Some(Mode::Color)
    }

    fn leading(&self, query: &str) -> Option<Row> {
        let hex = colors::normalize_hex(query)?;
        Some(color_row(&hex, &hex, "Copy HEX"))
    }

    fn mode_rows(&self, query: &str) -> Vec<Row> {
        let mut rows = Vec::new();
        if query.trim().is_empty() {
            rows.push(Row::new(
                RowKind::Color,
                "Pick a color from the screen",
                "Click copies HEX",
                RowAction::PickColor,
            ));
        }
        rows.extend(colors::search(query, 8).into_iter().map(|hit| {
            let subtitle = if hit.name == hit.hex {
                "Copy HEX".to_string()
            } else {
                format!("{}  Copy HEX", hit.hex)
            };
            color_row(&hit.name, &hit.hex, &subtitle)
        }));
        rows
    }
}

fn color_row(title: &str, hex: &str, subtitle: &str) -> Row {
    let mut row = Row::new(
        RowKind::Color,
        title,
        subtitle,
        RowAction::Copy(hex.to_string()),
    );
    if let Some(rgb) = colors::rgb(hex) {
        row = row.with_swatch(rgb);
    }
    row
}

/// Timer durations such as `90s`, `5m`, `5h` or `1h30m`.
pub struct Durations;

impl ResultProvider for Durations {
    fn mode(&self) -> Option<Mode> {
        Some(Mode::Timer)
    }

    fn leading(&self, query: &str) -> Option<Row> {
        duration_row(query)
    }

    fn mode_rows(&self, query: &str) -> Vec<Row> {
        duration_row(query).into_iter().collect()
    }
}

fn duration_row(query: &str) -> Option<Row> {
    let seconds = timer::parse_duration_seconds(query)?;
    Some(Row::new(
        RowKind::Duration,
        query.trim(),
        "Start Timer",
        RowAction::StartTimer(seconds),
    ))
}

/// Calculator result, evaluated in place with no code execution.
pub struct Calculator;

impl ResultProvider for Calculator {
    fn mode(&self) -> Option<Mode> {
        Some(Mode::Calculator)
    }

    fn leading(&self, query: &str) -> Option<Row> {
        if !calculator::is_expression(query) {
            return None;
        }
        calculator_row(query)
    }

    fn mode_rows(&self, query: &str) -> Vec<Row> {
        calculator_row(query).into_iter().collect()
    }
}

/// Emoji and symbol lookup from the bundled English table.
pub struct Emojis;

impl ResultProvider for Emojis {
    fn mode(&self) -> Option<Mode> {
        Some(Mode::Emoji)
    }

    fn leading(&self, query: &str) -> Option<Row> {
        emoji::exact(query).map(emoji_row)
    }

    fn mode_rows(&self, query: &str) -> Vec<Row> {
        emoji::search(query, 8).into_iter().map(emoji_row).collect()
    }
}

fn emoji_row(emoji: &'static emoji::Emoji) -> Row {
    Row::new(
        RowKind::Emoji,
        emoji.glyph,
        emoji.name,
        RowAction::Insert(emoji.glyph.to_string()),
    )
}

/// The routing decision for one typed query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Routed {
    pub mode: Option<Mode>,
    pub rows: Vec<Row>,
    /// The row Enter runs first; always the leading row.
    pub selected: usize,
}

/// Routes a query: an active mode suppresses global results; otherwise the
/// leading provider row goes first and the Ask AI row stays present.
pub struct Router {
    keywords: Keywords,
    providers: Vec<Box<dyn ResultProvider>>,
}

impl Router {
    pub fn new(keywords: Keywords) -> Self {
        Self::with_providers(
            keywords,
            vec![
                Box::new(Programs::default()),
                Box::new(Favorites::default()),
                Box::new(Colors),
                Box::new(Durations),
                Box::new(Calculator),
                Box::new(Emojis),
            ],
        )
    }

    pub fn with_providers(keywords: Keywords, providers: Vec<Box<dyn ResultProvider>>) -> Self {
        Self {
            keywords,
            providers,
        }
    }

    /// The resident Router: the real inventory, colors, Timers, calculator,
    /// emoji, Clipboard and Captures over the shared memory lists.
    pub fn with_library(
        keywords: Keywords,
        library: Rc<RefCell<Library>>,
        lists: Rc<RefCell<crate::lists::StoredLists>>,
    ) -> Self {
        Self::with_providers(
            keywords,
            vec![
                Box::new(LibraryProvider(library)),
                Box::new(Colors),
                Box::new(Durations),
                Box::new(Calculator),
                Box::new(Emojis),
                Box::new(crate::lists::StoredListsProvider::new(
                    lists.clone(),
                    Mode::Clipboard,
                )),
                Box::new(crate::lists::StoredListsProvider::new(lists, Mode::Capture)),
            ],
        )
    }

    pub fn set_keywords(&mut self, keywords: Keywords) {
        self.keywords = keywords;
    }

    pub fn keywords(&self) -> &Keywords {
        &self.keywords
    }

    pub fn route(&self, query: &str) -> Routed {
        if let Some((mode, rest)) = self.active_mode(query) {
            let rows = self
                .providers
                .iter()
                .filter(|provider| provider.mode() == Some(mode))
                .flat_map(|provider| provider.mode_rows(rest.trim()))
                .collect();
            return Routed {
                mode: Some(mode),
                rows,
                selected: 0,
            };
        }

        let query = query.trim();
        if query.is_empty() {
            let mut rows: Vec<Row> = self
                .providers
                .iter()
                .flat_map(|provider| provider.idle())
                .collect();
            rows.push(ask_ai_row());
            return Routed {
                mode: None,
                rows,
                selected: 0,
            };
        }

        let mut rows = Vec::new();
        if let Some(row) = self
            .providers
            .iter()
            .find_map(|provider| provider.leading(query))
        {
            rows.push(row);
        }
        rows.push(ask_ai_row());
        for provider in &self.providers {
            rows.extend(provider.matches(query));
        }

        Routed {
            mode: None,
            rows,
            selected: 0,
        }
    }

    pub(crate) fn active_mode<'q>(&self, query: &'q str) -> Option<(Mode, &'q str)> {
        [
            (Mode::Calculator, self.keywords.calculator.as_str()),
            (Mode::Emoji, self.keywords.emoji.as_str()),
            (Mode::Color, self.keywords.color.as_str()),
            (Mode::Clipboard, self.keywords.clipboard.as_str()),
            (Mode::Timer, self.keywords.timer.as_str()),
            (Mode::Capture, self.keywords.capture.as_str()),
        ]
        .into_iter()
        .find_map(|(mode, keyword)| {
            if keyword.is_empty() {
                return None;
            }
            query
                .strip_prefix(keyword)?
                .strip_prefix(' ')
                .map(|rest| (mode, rest))
        })
    }
}

fn ask_ai_row() -> Row {
    Row::new(
        RowKind::AskAi,
        "Ask AI",
        "Ask the assistant",
        RowAction::Stub,
    )
}

fn calculator_row(query: &str) -> Option<Row> {
    let result = calculator::evaluate(query.trim())?;
    Some(Row::new(
        RowKind::Calculator,
        result.clone(),
        "Copy result",
        RowAction::Copy(result),
    ))
}

fn name_prefix(names: &[String], query: &str) -> Option<String> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return None;
    }
    names
        .iter()
        .find(|name| name.to_lowercase().starts_with(&query))
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::{Favorites, Mode, Programs, ResultProvider, Router, RowAction, RowKind};
    use crate::settings::Keywords;

    fn default_router() -> Router {
        Router::new(Keywords::default())
    }

    #[test]
    fn a_keyword_followed_by_a_space_activates_its_mode_only() {
        let routed = default_router().route("1 2+2");

        assert_eq!(routed.mode, Some(Mode::Calculator));
        assert_eq!(routed.selected, 0);
        assert_eq!(routed.rows.len(), 1, "global results are suppressed");
        assert_eq!(routed.rows[0].kind, RowKind::Calculator);
        assert_eq!(routed.rows[0].title, "4");
        assert_eq!(routed.rows[0].subtitle, "Copy result");
    }

    #[test]
    fn a_bare_keyword_stays_global() {
        let routed = default_router().route("1");

        assert_eq!(routed.mode, None);
        assert_eq!(routed.rows[0].kind, RowKind::AskAi);
    }

    #[test]
    fn leaving_the_keyword_returns_to_global_results() {
        let router = default_router();

        let calculator = router.route("1 2+2");
        assert_eq!(calculator.mode, Some(Mode::Calculator));
        assert_eq!(calculator.rows.len(), 1);

        let global = router.route("1");
        assert_eq!(global.mode, None);
        assert_eq!(global.rows[0].kind, RowKind::AskAi);
    }

    #[test]
    fn ask_ai_leads_by_default_and_is_always_present() {
        let routed = default_router().route("hello");

        assert_eq!(routed.mode, None);
        assert_eq!(routed.rows[0].kind, RowKind::AskAi);
        assert_eq!(routed.rows[0].title, "Ask AI");
        assert_eq!(routed.selected, 0);
    }

    #[test]
    fn a_program_prefix_leads_before_ask_ai() {
        let router = Router::with_providers(
            Keywords::default(),
            vec![Box::new(Programs {
                names: vec!["Visual Studio Code".to_string()],
            })],
        );

        let routed = router.route("visual");

        assert_eq!(routed.rows[0].kind, RowKind::Program);
        assert_eq!(routed.rows[0].title, "Visual Studio Code");
        assert_eq!(routed.rows[0].action, RowAction::Stub);
        assert_eq!(routed.rows[1].kind, RowKind::AskAi);
    }

    #[test]
    fn a_favorite_prefix_leads_before_ask_ai() {
        let router = Router::with_providers(
            Keywords::default(),
            vec![Box::new(Favorites {
                names: vec!["YouTube".to_string()],
            })],
        );

        let routed = router.route("you");

        assert_eq!(routed.rows[0].kind, RowKind::Favorite);
        assert_eq!(routed.rows[0].title, "YouTube");
    }

    #[test]
    fn a_hex_color_leads() {
        let routed = default_router().route("#3b82f6");

        assert_eq!(routed.rows[0].kind, RowKind::Color);
        assert_eq!(routed.rows[0].title, "#3b82f6");
        assert_eq!(
            routed.rows[0].action,
            RowAction::Copy("#3b82f6".to_string())
        );
        assert_eq!(routed.rows[0].swatch, Some((0x3b, 0x82, 0xf6)));
        assert_eq!(routed.rows[1].kind, RowKind::AskAi);
    }

    #[test]
    fn a_duration_leads() {
        for (query, seconds) in [("5m", 300), ("5h", 18_000), ("90s", 90)] {
            let routed = default_router().route(query);
            assert_eq!(routed.rows[0].kind, RowKind::Duration, "{query}");
            assert_eq!(routed.rows[0].title, query);
            assert_eq!(
                routed.rows[0].action,
                RowAction::StartTimer(seconds),
                "{query}"
            );
            assert_eq!(routed.rows[0].subtitle, "Start Timer");
        }
    }

    #[test]
    fn a_math_expression_leads_with_its_result() {
        let routed = default_router().route("2 + 2");

        assert_eq!(routed.rows[0].kind, RowKind::Calculator);
        assert_eq!(routed.rows[0].title, "4");
        assert_eq!(routed.rows[0].action, RowAction::Copy("4".to_string()));
        assert_eq!(routed.rows[1].kind, RowKind::AskAi);
    }

    #[test]
    fn an_incomplete_expression_keeps_ask_ai_first() {
        let routed = default_router().route("2+");

        assert_eq!(routed.rows.len(), 1);
        assert_eq!(routed.rows[0].kind, RowKind::AskAi);
    }

    #[test]
    fn an_exact_emoji_name_leads_before_ask_ai() {
        let routed = default_router().route("red heart");

        assert_eq!(routed.rows[0].kind, RowKind::Emoji);
        assert_eq!(routed.rows[0].title, "❤️");
        assert_eq!(routed.rows[0].subtitle, "red heart");
        assert_eq!(routed.rows[0].action, RowAction::Insert("❤️".to_string()));
        assert_eq!(routed.rows[1].kind, RowKind::AskAi);
    }

    #[test]
    fn a_mode_with_no_query_shows_only_its_own_rows() {
        let router = default_router();

        for (query, mode) in [
            ("1 ", Mode::Calculator),
            ("e ", Mode::Emoji),
            ("t ", Mode::Timer),
        ] {
            let routed = router.route(query);
            assert_eq!(routed.mode, Some(mode), "{query}");
            assert!(routed.rows.is_empty(), "{query}");
        }

        let color = router.route("c ");
        assert_eq!(color.mode, Some(Mode::Color));
        assert_eq!(color.rows.len(), 1, "no global results are mixed in");
        assert_eq!(color.rows[0].title, "Pick a color from the screen");
        assert_eq!(color.rows[0].action, RowAction::PickColor);
    }

    #[test]
    fn an_active_mode_shows_only_its_own_rows() {
        let routed = default_router().route("e heart");

        assert_eq!(routed.mode, Some(Mode::Emoji));
        assert_eq!(routed.rows[0].kind, RowKind::Emoji);
        assert!(routed
            .rows
            .iter()
            .all(|row| row.kind == RowKind::Emoji && row.kind != RowKind::AskAi));
        assert!(!routed.rows.iter().any(|row| row.kind == RowKind::AskAi));
    }

    #[test]
    fn color_mode_finds_names_with_a_swatch() {
        let routed = default_router().route("c light blue");

        assert_eq!(routed.mode, Some(Mode::Color));
        assert_eq!(routed.rows[0].kind, RowKind::Color);
        assert_eq!(routed.rows[0].title, "lightblue");
        assert_eq!(routed.rows[0].subtitle, "#add8e6  Copy HEX");
        assert_eq!(
            routed.rows[0].action,
            RowAction::Copy("#add8e6".to_string())
        );
        assert_eq!(routed.rows[0].swatch, Some((0xad, 0xd8, 0xe6)));
    }

    #[test]
    fn color_mode_finds_and_normalizes_hex() {
        let routed = default_router().route("c #3B8");

        assert_eq!(routed.mode, Some(Mode::Color));
        assert_eq!(routed.rows[0].title, "#33bb88");
        assert_eq!(
            routed.rows[0].action,
            RowAction::Copy("#33bb88".to_string())
        );
    }

    #[test]
    fn emoji_mode_searches_names_and_symbols() {
        let routed = default_router().route("e heart");
        assert_eq!(routed.rows[0].title, "❤️");
        assert_eq!(routed.rows[0].subtitle, "red heart");
        assert_eq!(routed.rows[0].action, RowAction::Insert("❤️".to_string()));

        let arrows = default_router().route("e arrow right");
        assert!(arrows.rows.iter().any(|row| row.title == "→"));
        assert!(arrows.rows.iter().all(|row| row.kind == RowKind::Emoji));
    }

    #[test]
    fn timer_mode_parses_the_rest_of_the_query() {
        let routed = default_router().route("t 1h30m");

        assert_eq!(routed.mode, Some(Mode::Timer));
        assert_eq!(routed.rows[0].kind, RowKind::Duration);
        assert_eq!(routed.rows[0].title, "1h30m");
        assert_eq!(routed.rows[0].action, RowAction::StartTimer(5_400));
    }

    #[test]
    fn a_changed_keyword_applies_to_the_next_query() {
        let mut router = Router::new(Keywords::default());
        let keywords = Keywords {
            calculator: "calc".to_string(),
            ..Keywords::default()
        };
        router.set_keywords(keywords);

        assert_eq!(router.route("1 2+2").mode, None);
        assert_eq!(router.route("calc 2+2").rows[0].title, "4");
    }

    #[test]
    fn providers_can_supply_further_matching_rows() {
        struct Extra;

        impl ResultProvider for Extra {
            fn leading(&self, _query: &str) -> Option<super::Row> {
                None
            }

            fn matches(&self, query: &str) -> Vec<super::Row> {
                if query == "hello" {
                    vec![super::Row::new(
                        RowKind::Program,
                        "Hello",
                        "Program",
                        RowAction::Stub,
                    )]
                } else {
                    Vec::new()
                }
            }
        }

        let router = Router::with_providers(Keywords::default(), vec![Box::new(Extra)]);
        let routed = router.route("hello");

        assert_eq!(routed.rows[0].kind, RowKind::AskAi);
        assert_eq!(routed.rows[1].kind, RowKind::Program);
        assert_eq!(routed.rows[1].title, "Hello");
    }
}
