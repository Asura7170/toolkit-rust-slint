use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use crate::calculator;
use crate::library::{Library, LibraryProvider};
use crate::settings::Keywords;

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
    /// Not wired yet; tickets 04 and 05 plug in the real action.
    Stub,
}

/// One selectable row in the Bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub kind: RowKind,
    pub title: String,
    pub subtitle: String,
    pub action: RowAction,
    pub icon: Option<IconSource>,
}

impl Row {
    pub fn new(kind: RowKind, title: impl Into<String>, subtitle: &str, action: RowAction) -> Self {
        Self {
            kind,
            title: title.into(),
            subtitle: subtitle.to_string(),
            action,
            icon: None,
        }
    }
}

/// A pluggable source of Bar rows. The real program, Favorite, color, emoji and
/// LLM sources arrive in tickets 03, 04 and 05; the seam already ranks them.
pub trait ResultProvider {
    /// The row this provider wants to lead with, or `None`.
    fn leading(&self, query: &str) -> Option<Row>;

    /// Further matching rows, already ranked by the provider.
    fn matches(&self, _query: &str) -> Vec<Row> {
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

/// Color detection hook (ticket 05): hex values only for now.
pub struct ColorHex;

impl ResultProvider for ColorHex {
    fn leading(&self, query: &str) -> Option<Row> {
        let query = query.trim();
        is_hex_color(query).then(|| Row::new(RowKind::Color, query, "Color", RowAction::Stub))
    }
}

/// Duration detection hook (ticket 05): `90s`, `5m` and `5h` lead as a Timer row.
pub struct Durations;

impl ResultProvider for Durations {
    fn leading(&self, query: &str) -> Option<Row> {
        parse_duration_seconds(query)
            .map(|_| Row::new(RowKind::Duration, query.trim(), "Timer", RowAction::Stub))
    }
}

/// Calculator result, evaluated in place with no code execution.
pub struct Calculator;

impl ResultProvider for Calculator {
    fn leading(&self, query: &str) -> Option<Row> {
        if !calculator::is_expression(query) {
            return None;
        }
        calculator_row(query)
    }
}

/// Emoji name hook (ticket 05): the bundled dataset will provide the names.
#[derive(Clone, Debug, Default)]
pub struct EmojiNames {
    pub names: Vec<String>,
}

impl ResultProvider for EmojiNames {
    fn leading(&self, query: &str) -> Option<Row> {
        let query = query.trim();
        if query.is_empty() {
            return None;
        }
        self.names
            .iter()
            .any(|name| name.eq_ignore_ascii_case(query))
            .then(|| Row::new(RowKind::Emoji, query, "Emoji", RowAction::Stub))
    }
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
                Box::new(ColorHex),
                Box::new(Durations),
                Box::new(Calculator),
                Box::new(EmojiNames::default()),
            ],
        )
    }

    pub fn with_providers(keywords: Keywords, providers: Vec<Box<dyn ResultProvider>>) -> Self {
        Self {
            keywords,
            providers,
        }
    }

    /// The resident Router: the real inventory plus the pure providers.
    pub fn with_library(keywords: Keywords, library: Rc<RefCell<Library>>) -> Self {
        Self::with_providers(
            keywords,
            vec![
                Box::new(LibraryProvider(library)),
                Box::new(ColorHex),
                Box::new(Durations),
                Box::new(Calculator),
                Box::new(EmojiNames::default()),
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
            let rows = match mode {
                Mode::Calculator => calculator_row(rest.trim()).into_iter().collect(),
                // Later tickets wire these modes' own results.
                _ => Vec::new(),
            };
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

    fn active_mode<'q>(&self, query: &'q str) -> Option<(Mode, &'q str)> {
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

/// `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`.
pub fn is_hex_color(query: &str) -> bool {
    let Some(digits) = query.trim().strip_prefix('#') else {
        return false;
    };
    matches!(digits.len(), 3 | 4 | 6 | 8) && digits.chars().all(|c| c.is_ascii_hexdigit())
}

/// Parses `90s`, `5m` (minutes) and `5h` into whole seconds.
pub fn parse_duration_seconds(query: &str) -> Option<u64> {
    let query = query.trim().to_ascii_lowercase();
    let unit = query.chars().last()?;
    let amount = &query[..query.len() - unit.len_utf8()];
    let multiplier = match unit {
        's' => 1.0,
        'm' => 60.0,
        'h' => 3600.0,
        _ => return None,
    };
    let amount: f64 = amount.parse().ok()?;
    if !amount.is_finite() || amount <= 0.0 {
        return None;
    }
    let seconds = (amount * multiplier).round();
    (seconds >= 1.0 && seconds <= u64::MAX as f64).then_some(seconds as u64)
}
#[cfg(test)]
mod tests {
    use super::{
        EmojiNames, Favorites, Mode, Programs, ResultProvider, Router, RowAction, RowKind,
    };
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
        assert_eq!(routed.rows[1].kind, RowKind::AskAi);
    }

    #[test]
    fn a_duration_leads() {
        for query in ["5m", "5h", "90s"] {
            let routed = default_router().route(query);
            assert_eq!(routed.rows[0].kind, RowKind::Duration, "{query}");
            assert_eq!(routed.rows[0].title, query);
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
    fn an_emoji_name_leads_when_the_dataset_knows_it() {
        let router = Router::with_providers(
            Keywords::default(),
            vec![Box::new(EmojiNames {
                names: vec!["heart".to_string()],
            })],
        );

        let routed = router.route("heart");

        assert_eq!(routed.rows[0].kind, RowKind::Emoji);
        assert_eq!(routed.rows[1].kind, RowKind::AskAi);
    }

    #[test]
    fn a_mode_with_no_query_shows_no_rows_and_no_global_mixing() {
        let routed = default_router().route("1 ");

        assert_eq!(routed.mode, Some(Mode::Calculator));
        assert!(routed.rows.is_empty());
    }

    #[test]
    fn a_non_calculator_mode_suppresses_global_results() {
        let router = Router::with_providers(
            Keywords::default(),
            vec![Box::new(EmojiNames {
                names: vec!["heart".to_string()],
            })],
        );

        let routed = router.route("e heart");

        assert_eq!(routed.mode, Some(Mode::Emoji));
        assert!(routed.rows.is_empty());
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
