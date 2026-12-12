use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::programs::Program;
use crate::routing::{IconSource, LaunchTarget, ResultProvider, Row, RowAction, RowKind};

/// How many Recents are kept in memory.
pub const RECENTS_CAPACITY: usize = 30;
/// A download must keep its size for this long before it is shown.
pub const STABLE_AFTER_MS: u64 = 2_000;

const PARTIAL_EXTENSIONS: [&str; 5] = ["crdownload", "part", "partial", "download", "opdownload"];

/// A Favorite: a website or program the user saved under a name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Favorite {
    pub name: String,
    pub target: LaunchTarget,
}

impl Favorite {
    pub fn program(name: impl Into<String>, path: impl Into<PathBuf>) -> Self {
        Self {
            name: name.into(),
            target: LaunchTarget::Path(path.into()),
        }
    }

    pub fn url(name: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            target: LaunchTarget::Url(url.into()),
        }
    }

    fn icon(&self) -> Option<IconSource> {
        match &self.target {
            LaunchTarget::Path(path) => Some(IconSource::File(path.clone())),
            LaunchTarget::AppId(id) => Some(IconSource::AppId(id.clone())),
            LaunchTarget::Url(_) => None,
        }
    }
}

/// Favorites persisted as one objects with tab-separated fields per line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Favorites {
    items: Vec<Favorite>,
}

impl Favorites {
    pub fn items(&self) -> &[Favorite] {
        &self.items
    }

    /// Adds a Favorite unless its name or target is already saved.
    pub fn add(&mut self, favorite: Favorite) -> bool {
        if self.items.iter().any(|existing| {
            existing.name.eq_ignore_ascii_case(&favorite.name) || existing.target == favorite.target
        }) {
            return false;
        }
        self.items.push(favorite);
        true
    }

    pub fn remove(&mut self, index: usize) -> bool {
        if index >= self.items.len() {
            return false;
        }
        self.items.remove(index);
        true
    }

    pub fn from_text(text: &str) -> Self {
        let items = text
            .lines()
            .filter_map(|line| {
                let mut fields = line.split('\t');
                let kind = fields.next()?;
                let name = fields.next()?.trim();
                let target = fields.next()?;
                if name.is_empty() || target.is_empty() || fields.next().is_some() {
                    return None;
                }
                match kind {
                    "program" => Some(Favorite::program(name, target)),
                    "url" => Some(Favorite::url(name, target)),
                    "app" => Some(Favorite {
                        name: name.to_string(),
                        target: LaunchTarget::AppId(target.to_string()),
                    }),
                    _ => None,
                }
            })
            .collect();
        Self { items }
    }

    pub fn to_text(&self) -> String {
        let mut text = String::new();
        for favorite in &self.items {
            let (kind, target) = match &favorite.target {
                LaunchTarget::Path(path) => ("program", path.to_string_lossy().into_owned()),
                LaunchTarget::Url(url) => ("url", url.clone()),
                LaunchTarget::AppId(id) => ("app", id.clone()),
            };
            text.push_str(&format!("{kind}\t{}\t{target}\n", favorite.name));
        }
        text
    }

    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .map(|text| Self::from_text(&text))
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| format!("favorites folder: {error}"))?;
        }
        fs::write(path, self.to_text()).map_err(|error| format!("favorites file: {error}"))
    }

    fn contains_target(&self, target: &LaunchTarget) -> bool {
        self.items.iter().any(|favorite| &favorite.target == target)
    }

    fn rows(&self) -> Vec<Row> {
        self.items
            .iter()
            .map(|favorite| Row {
                kind: RowKind::Favorite,
                title: favorite.name.clone(),
                subtitle: "Favorite".to_string(),
                action: RowAction::Open(favorite.target.clone()),
                icon: favorite.icon(),
                swatch: None,
            })
            .collect()
    }
}

/// One openable entry recorded in Recents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibraryItem {
    pub kind: RowKind,
    pub title: String,
    pub subtitle: String,
    pub target: LaunchTarget,
    pub icon: Option<IconSource>,
}

impl LibraryItem {
    pub fn row(&self) -> Row {
        Row {
            kind: self.kind,
            title: self.title.clone(),
            subtitle: self.subtitle.clone(),
            action: RowAction::Open(self.target.clone()),
            icon: self.icon.clone(),
            swatch: None,
        }
    }

    pub fn download(path: PathBuf) -> Self {
        let title = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned());
        Self {
            kind: RowKind::Download,
            title,
            subtitle: "Download".to_string(),
            target: LaunchTarget::Path(path.clone()),
            icon: Some(IconSource::File(path)),
        }
    }
}

/// The last opened items, newest first, in memory only.
#[derive(Clone, Debug)]
pub struct Recents {
    capacity: usize,
    items: Vec<LibraryItem>,
}

impl Recents {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            items: Vec::new(),
        }
    }

    pub fn items(&self) -> &[LibraryItem] {
        &self.items
    }

    /// Records an item at the front, moving a duplicate with the same target.
    pub fn record(&mut self, item: LibraryItem) {
        if let Some(index) = self
            .items
            .iter()
            .position(|existing| existing.target == item.target)
        {
            self.items.remove(index);
        }
        self.items.insert(0, item);
        self.items.truncate(self.capacity);
    }
}

impl Default for Recents {
    fn default() -> Self {
        Self::new(RECENTS_CAPACITY)
    }
}

/// A file found in the Downloads known folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadCandidate {
    pub path: PathBuf,
    pub size: u64,
    /// Last modification time in milliseconds since the Unix epoch.
    pub modified_ms: u64,
}

#[derive(Clone, Copy)]
struct Seen {
    size: u64,
    stable_since_ms: u64,
}

/// Tracks download sizes between scans so only files that stopped growing show.
#[derive(Default)]
pub struct Downloads {
    seen: HashMap<PathBuf, Seen>,
}

impl Downloads {
    pub fn scan(
        &mut self,
        candidates: Vec<DownloadCandidate>,
        now_ms: u64,
    ) -> Vec<DownloadCandidate> {
        let mut stable = Vec::new();
        let mut present = HashSet::new();
        for candidate in candidates {
            if is_partial(&candidate.path) {
                continue;
            }
            present.insert(candidate.path.clone());
            match self.seen.get_mut(&candidate.path) {
                Some(seen) if seen.size == candidate.size => {
                    if now_ms.saturating_sub(seen.stable_since_ms) >= STABLE_AFTER_MS {
                        stable.push(candidate);
                    }
                }
                Some(seen) => {
                    *seen = Seen {
                        size: candidate.size,
                        stable_since_ms: now_ms,
                    };
                }
                None => {
                    let modified = candidate.modified_ms.min(now_ms);
                    self.seen.insert(
                        candidate.path.clone(),
                        Seen {
                            size: candidate.size,
                            stable_since_ms: modified,
                        },
                    );
                    if now_ms.saturating_sub(modified) >= STABLE_AFTER_MS {
                        stable.push(candidate);
                    }
                }
            }
        }
        self.seen.retain(|path, _| present.contains(path));

        stable.sort_by_key(|candidate| std::cmp::Reverse(candidate.modified_ms));
        stable
    }
}

/// True for browser download artifacts that must never show in the Bar.
pub fn is_partial(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| PARTIAL_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// The in-memory Bar inventory: programs, Favorites, downloads and Recents.
pub struct Library {
    programs: Vec<Program>,
    favorites: Favorites,
    recents: Recents,
    downloads: Downloads,
    recorded_downloads: HashSet<PathBuf>,
    /// Opens per target this session; a ranking tie-break only, never persisted.
    uses: HashMap<LaunchTarget, u64>,
}

impl Library {
    pub fn new(favorites: Favorites) -> Self {
        Self {
            programs: Vec::new(),
            favorites,
            recents: Recents::default(),
            downloads: Downloads::default(),
            recorded_downloads: HashSet::new(),
            uses: HashMap::new(),
        }
    }

    pub fn recents(&self) -> &Recents {
        &self.recents
    }

    pub fn favorites(&self) -> &[Favorite] {
        self.favorites.items()
    }

    pub fn add_favorite(&mut self, favorite: Favorite) -> bool {
        self.favorites.add(favorite)
    }

    pub fn remove_favorite(&mut self, index: usize) -> bool {
        self.favorites.remove(index)
    }

    pub fn save_favorites(&self, path: &Path) -> Result<(), String> {
        self.favorites.save(path)
    }

    pub fn set_programs(&mut self, programs: Vec<Program>) {
        self.programs = programs;
    }

    /// Records newly stable downloads in Recents, newest first.
    pub fn refresh_downloads(&mut self, candidates: Vec<DownloadCandidate>, now_ms: u64) -> bool {
        let stable = self.downloads.scan(candidates, now_ms);
        let mut added = false;
        // Oldest first: each record prepends, so the newest download ends up on top.
        for download in stable.into_iter().rev() {
            // A download is recorded once per session, so eviction never brings it back.
            if !self.recorded_downloads.insert(download.path.clone()) {
                continue;
            }
            self.recents.record(LibraryItem::download(download.path));
            added = true;
        }
        added
    }

    pub fn record(&mut self, item: LibraryItem) {
        self.note_use(&item.target);
        self.recents.record(item);
    }

    fn note_use(&mut self, target: &LaunchTarget) {
        *self.uses.entry(target.clone()).or_insert(0) += 1;
    }

    fn uses_of(&self, target: &LaunchTarget) -> u64 {
        self.uses.get(target).copied().unwrap_or(0)
    }

    /// Records a foreground application under its program name when the inventory knows it.
    pub fn record_foreground(&mut self, path: &Path) {
        if path.as_os_str().is_empty() {
            return;
        }
        let program = self
            .programs
            .iter()
            .find(|program| program.target == LaunchTarget::Path(path.to_path_buf()));
        let title = program
            .map(|program| program.name.clone())
            .or_else(|| {
                path.file_stem()
                    .map(|stem| stem.to_string_lossy().into_owned())
            })
            .unwrap_or_else(|| path.to_string_lossy().into_owned());
        let icon = program
            .and_then(|program| program.icon.clone())
            .or_else(|| Some(IconSource::File(path.to_path_buf())));
        self.note_use(&LaunchTarget::Path(path.to_path_buf()));
        self.recents.record(LibraryItem {
            kind: RowKind::Program,
            title,
            subtitle: "Program".to_string(),
            target: LaunchTarget::Path(path.to_path_buf()),
            icon,
        });
    }

    /// The empty Bar: Favorites first, then Recents newest first, without repeats.
    pub fn idle_rows(&self) -> Vec<Row> {
        let mut rows = self.favorites.rows();
        for item in self.recents.items() {
            if !self.favorites.contains_target(&item.target) {
                rows.push(item.row());
            }
        }
        rows
    }

    /// Typed results ordered exact name, then prefix, then substring.
    pub fn ranked_rows(&self, query: &str) -> Vec<Row> {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return Vec::new();
        }
        let mut ranked: Vec<(u8, u8, std::cmp::Reverse<u64>, String, Row)> = Vec::new();
        for program in &self.programs {
            if let Some(quality) = match_quality(&program.name, &query) {
                ranked.push((
                    quality,
                    0,
                    std::cmp::Reverse(self.uses_of(&program.target)),
                    program.name.to_lowercase(),
                    Row {
                        kind: RowKind::Program,
                        title: program.name.clone(),
                        subtitle: "Program".to_string(),
                        action: RowAction::Open(program.target.clone()),
                        icon: program.icon.clone(),
                        swatch: None,
                    },
                ));
            }
        }
        for favorite in self.favorites.items() {
            if let Some(quality) = match_quality(&favorite.name, &query) {
                ranked.push((
                    quality,
                    1,
                    std::cmp::Reverse(self.uses_of(&favorite.target)),
                    favorite.name.to_lowercase(),
                    Row {
                        kind: RowKind::Favorite,
                        title: favorite.name.clone(),
                        subtitle: "Favorite".to_string(),
                        action: RowAction::Open(favorite.target.clone()),
                        icon: favorite.icon(),
                        swatch: None,
                    },
                ));
            }
        }
        ranked.sort_by(|a, b| (a.0, a.1, a.2, &a.3).cmp(&(b.0, b.1, b.2, &b.3)));
        ranked.into_iter().map(|(_, _, _, _, row)| row).collect()
    }
}

fn match_quality(name: &str, lowercase_query: &str) -> Option<u8> {
    let name = name.to_lowercase();
    if name == lowercase_query {
        Some(0)
    } else if name.starts_with(lowercase_query) {
        Some(1)
    } else if name.contains(lowercase_query) {
        Some(2)
    } else {
        None
    }
}

/// The ResultProvider seam backed by the real inventory.
pub struct LibraryProvider(pub Rc<RefCell<Library>>);

impl ResultProvider for LibraryProvider {
    fn leading(&self, query: &str) -> Option<Row> {
        // Only an exact or prefix match leads, displacing Ask AI; a
        // substring match still lists below it.
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return None;
        }
        self.0
            .borrow()
            .ranked_rows(&query)
            .into_iter()
            .next()
            .filter(|row| row.title.to_lowercase().starts_with(&query))
    }

    fn matches(&self, query: &str) -> Vec<Row> {
        let rows = self.0.borrow().ranked_rows(query);
        // The leading row is consumed by leading(); without one (a
        // substring-only query) every ranked row stays below Ask AI.
        if self.leading(query).is_some() {
            rows.into_iter().skip(1).collect()
        } else {
            rows
        }
    }

    fn idle(&self) -> Vec<Row> {
        self.0.borrow().idle_rows()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        is_partial, DownloadCandidate, Downloads, Favorite, Favorites, Library, LibraryItem,
        Recents,
    };
    use crate::programs::Program;
    use crate::routing::{IconSource, LaunchTarget, ResultProvider, RowKind};
    use std::path::{Path, PathBuf};

    fn item(name: &str, target: &str) -> LibraryItem {
        LibraryItem {
            kind: RowKind::Program,
            title: name.to_string(),
            subtitle: "Program".to_string(),
            target: LaunchTarget::Path(PathBuf::from(target)),
            icon: None,
        }
    }

    fn download(path: &str, size: u64, modified_ms: u64) -> DownloadCandidate {
        DownloadCandidate {
            path: PathBuf::from(path),
            size,
            modified_ms,
        }
    }

    #[test]
    fn recents_are_newest_first_and_keep_one_entry_per_target() {
        let mut recents = Recents::new(10);
        recents.record(item("First", "/first.exe"));
        recents.record(item("Second", "/second.exe"));
        recents.record(item("First again", "/first.exe"));

        assert_eq!(recents.items().len(), 2);
        assert_eq!(recents.items()[0].title, "First again");
        assert_eq!(recents.items()[1].title, "Second");
    }

    #[test]
    fn recents_evict_the_oldest_item_at_capacity() {
        let mut recents = Recents::new(2);
        recents.record(item("One", "/one.exe"));
        recents.record(item("Two", "/two.exe"));
        recents.record(item("Three", "/three.exe"));

        assert_eq!(recents.items().len(), 2);
        assert_eq!(recents.items()[0].title, "Three");
        assert_eq!(recents.items()[1].title, "Two");
    }

    #[test]
    fn partial_download_artifacts_are_recognised_case_insensitively() {
        for name in [
            "movie.mp4.crdownload",
            "archive.zip.part",
            "setup.exe.partial",
            "file.download",
            "file.opdownload",
            "FILE.CRDOWNLOAD",
        ] {
            assert!(is_partial(Path::new(name)), "{name}");
        }
        assert!(!is_partial(Path::new("movie.mp4")));
    }

    #[test]
    fn a_download_appears_only_after_its_size_is_stable() {
        let mut downloads = Downloads::default();
        let candidates = vec![download("/Downloads/movie.mp4", 100, 10_000)];

        assert!(downloads.scan(candidates.clone(), 10_000).is_empty());
        assert!(downloads.scan(candidates.clone(), 11_000).is_empty());
        assert_eq!(downloads.scan(candidates, 12_000).len(), 1);
    }

    #[test]
    fn a_growing_download_waits_for_the_new_size_to_settle() {
        let mut downloads = Downloads::default();
        downloads.scan(vec![download("/Downloads/movie.mp4", 100, 10_000)], 10_000);
        downloads.scan(vec![download("/Downloads/movie.mp4", 200, 10_500)], 11_000);

        assert!(downloads
            .scan(vec![download("/Downloads/movie.mp4", 200, 10_500)], 12_000)
            .is_empty());
        assert_eq!(
            downloads
                .scan(vec![download("/Downloads/movie.mp4", 200, 10_500)], 13_000)
                .len(),
            1
        );
    }

    #[test]
    fn an_old_download_shows_at_once_and_newest_first() {
        let mut downloads = Downloads::default();
        let stable = downloads.scan(
            vec![
                download("/Downloads/older.pdf", 10, 5_000),
                download("/Downloads/newer.pdf", 20, 8_000),
                download("/Downloads/half.zip.crdownload", 30, 9_000),
            ],
            10_000,
        );

        assert_eq!(stable.len(), 2);
        assert_eq!(stable[0].path, Path::new("/Downloads/newer.pdf"));
        assert_eq!(stable[1].path, Path::new("/Downloads/older.pdf"));
    }

    #[test]
    fn downloads_enter_recents_newest_first_without_repeats() {
        let mut library = Library::new(Favorites::default());
        let candidates = vec![
            download("/Downloads/older.pdf", 10, 5_000),
            download("/Downloads/newer.pdf", 20, 8_000),
        ];

        assert!(library.refresh_downloads(candidates.clone(), 10_000));
        assert!(!library.refresh_downloads(candidates.clone(), 20_000));

        let titles: Vec<&str> = library
            .recents()
            .items()
            .iter()
            .map(|item| item.title.as_str())
            .collect();
        assert_eq!(titles, ["newer.pdf", "older.pdf"]);
    }

    #[test]
    fn a_repeated_download_scan_does_not_bump_old_downloads_over_newer_recents() {
        let mut library = Library::new(Favorites::default());
        let candidates = vec![download("/Downloads/movie.mp4", 10, 5_000)];
        library.refresh_downloads(candidates.clone(), 10_000);
        library.record(item("Editor", "C:\\Editor\\editor.exe"));

        assert!(!library.refresh_downloads(candidates, 20_000));
        assert_eq!(library.recents().items()[0].title, "Editor");
    }

    #[test]
    fn an_evicted_download_does_not_come_back_on_the_next_scan() {
        let mut library = Library::new(Favorites::default());
        let candidates = vec![download("/Downloads/movie.mp4", 10, 5_000)];
        assert!(library.refresh_downloads(candidates.clone(), 10_000));
        for index in 0..super::RECENTS_CAPACITY {
            library.record(item(&format!("App {index}"), &format!("/app{index}.exe")));
        }

        assert!(!library.refresh_downloads(candidates, 20_000));
        assert!(library
            .idle_rows()
            .iter()
            .all(|row| row.kind != RowKind::Download));
    }

    #[test]
    fn favorites_reject_duplicate_names_and_targets_and_remove_by_index() {
        let mut favorites = Favorites::default();
        assert!(favorites.add(Favorite::url("YouTube", "https://www.youtube.com")));
        assert!(!favorites.add(Favorite::url("youtube", "https://other.example")));
        assert!(!favorites.add(Favorite::url("Other", "https://www.youtube.com")));
        assert!(favorites.add(Favorite::program("Editor", "C:\\Editor\\editor.exe")));

        assert_eq!(favorites.items().len(), 2);
        assert!(favorites.remove(0));
        assert_eq!(favorites.items()[0].name, "Editor");
        assert!(!favorites.remove(5));
    }

    #[test]
    fn favorites_round_trip_through_the_minimal_file_format() {
        let path =
            std::env::temp_dir().join(format!("toolkit-favorites-{}.tsv", std::process::id()));
        let favorites = Favorites::from_text(
            "url\tYouTube\thttps://www.youtube.com\nprogram\tEditor\tC:\\Editor\\editor.exe\nbad line\n",
        );

        assert_eq!(favorites.items().len(), 2);
        favorites.save(&path).expect("favorites save");
        assert_eq!(Favorites::load(&path), favorites);
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn the_empty_bar_lists_favorites_first_then_recents_without_repeats() {
        let mut library = Library::new(Favorites::from_text(
            "url\tYouTube\thttps://www.youtube.com\n",
        ));
        library.record(LibraryItem {
            kind: RowKind::Favorite,
            title: "YouTube".to_string(),
            subtitle: "Favorite".to_string(),
            target: LaunchTarget::Url("https://www.youtube.com".to_string()),
            icon: None,
        });
        library.record(item("Editor", "C:\\Editor\\editor.exe"));

        let rows = library.idle_rows();

        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].kind, RowKind::Favorite);
        assert_eq!(rows[0].title, "YouTube");
        assert_eq!(rows[1].kind, RowKind::Program);
        assert_eq!(rows[1].title, "Editor");
    }

    #[test]
    fn typed_names_rank_exact_then_prefix_then_substring() {
        let mut library = Library::new(Favorites::from_text(
            "url\tCode tips\thttps://example.com/tips\n",
        ));
        library.set_programs(vec![
            Program {
                name: "Code".to_string(),
                target: LaunchTarget::Path(PathBuf::from("/code.exe")),
                icon: Some(IconSource::File(PathBuf::from("/code.exe"))),
            },
            Program {
                name: "Visual Studio Code".to_string(),
                target: LaunchTarget::Path(PathBuf::from("/vs-code.exe")),
                icon: Some(IconSource::File(PathBuf::from("/vs-code.exe"))),
            },
            Program {
                name: "Encode".to_string(),
                target: LaunchTarget::Path(PathBuf::from("/encode.exe")),
                icon: None,
            },
        ]);

        let rows = library.ranked_rows("code");

        assert_eq!(rows[0].title, "Code");
        assert_eq!(rows[1].title, "Code tips");
        assert_eq!(rows[2].title, "Encode");
        assert_eq!(rows[3].title, "Visual Studio Code");
    }

    #[test]
    fn a_foreground_switch_records_the_program_from_the_inventory() {
        let mut library = Library::new(Favorites::default());
        library.set_programs(vec![Program {
            name: "Visual Studio Code".to_string(),
            target: LaunchTarget::Path(PathBuf::from("C:\\Code\\Code.exe")),
            icon: Some(IconSource::AppId("code".to_string())),
        }]);

        library.record_foreground(Path::new("C:\\Code\\Code.exe"));

        let recent = &library.recents().items()[0];
        assert_eq!(recent.title, "Visual Studio Code");
        assert_eq!(recent.subtitle, "Program");
        assert_eq!(recent.icon, Some(IconSource::AppId("code".to_string())));
    }

    #[test]
    fn a_provider_exposes_the_empty_bar_and_typed_rows() {
        let mut library = Library::new(Favorites::from_text(
            "url\tYouTube\thttps://www.youtube.com\n",
        ));
        library.set_programs(vec![Program {
            name: "Visual Studio Code".to_string(),
            target: LaunchTarget::Path(PathBuf::from("/code.exe")),
            icon: None,
        }]);
        let provider = super::LibraryProvider(std::rc::Rc::new(std::cell::RefCell::new(library)));

        assert_eq!(provider.idle().len(), 1);
        assert_eq!(provider.leading("visual").unwrap().kind, RowKind::Program);
        assert_eq!(
            provider.leading("visual").unwrap().title,
            "Visual Studio Code"
        );
        assert!(provider.matches("visual").is_empty());
    }

    #[test]
    fn a_substring_only_match_does_not_lead_so_ask_ai_stays_first() {
        let mut library = Library::new(Favorites::default());
        library.set_programs(vec![Program {
            name: "Visual Studio Code".to_string(),
            target: LaunchTarget::Path(PathBuf::from("/code.exe")),
            icon: None,
        }]);
        let provider = super::LibraryProvider(std::rc::Rc::new(std::cell::RefCell::new(library)));

        assert_eq!(
            provider.leading("studio"),
            None,
            "a substring match is not the start of the name, so Ask AI leads"
        );
        let matches = provider.matches("studio");
        assert_eq!(
            matches.len(),
            1,
            "the substring row still lists after Ask AI"
        );
        assert_eq!(matches[0].title, "Visual Studio Code");
        assert!(provider.leading("visual").is_some(), "a prefix still leads");
        assert!(
            provider.leading("visual studio code").is_some(),
            "an exact name still leads"
        );
    }

    #[test]
    fn the_most_used_item_wins_within_the_same_quality_and_kind() {
        let programs = || {
            vec![
                Program {
                    name: "Alpha One".to_string(),
                    target: LaunchTarget::Path(PathBuf::from("/one.exe")),
                    icon: None,
                },
                Program {
                    name: "Alpha Two".to_string(),
                    target: LaunchTarget::Path(PathBuf::from("/two.exe")),
                    icon: None,
                },
            ]
        };
        let mut library = Library::new(Favorites::default());
        library.set_programs(programs());
        library.record(item("Alpha One", "/one.exe"));
        library.record(item("Alpha Two", "/two.exe"));
        library.record(item("Alpha Two", "/two.exe"));

        let rows = library.ranked_rows("alpha");
        assert_eq!(rows[0].title, "Alpha Two", "used twice beats used once");
        assert_eq!(rows[1].title, "Alpha One");

        // Counts live only in memory: a fresh Library (a restart) ranks by name.
        let mut restarted = Library::new(Favorites::default());
        restarted.set_programs(programs());
        let rows = restarted.ranked_rows("alpha");
        assert_eq!(rows[0].title, "Alpha One", "no counts survive a restart");
        assert_eq!(rows[1].title, "Alpha Two");
    }

    #[test]
    fn a_favorite_without_an_icon_still_lists_cleanly() {
        let favorites = Favorites::from_text("url\tYouTube\thttps://www.youtube.com\n");
        let favorite = &favorites.items()[0];
        assert_eq!(
            favorite.target,
            LaunchTarget::Url("https://www.youtube.com".to_string())
        );
        assert!(matches!(favorite, Favorite { .. }));
    }
}
