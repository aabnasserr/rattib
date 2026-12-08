use crate::categories::{self, CATEGORIES, FOLDERS, INSTALLERS};
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    pub root: PathBuf,
    pub auto_mode: bool,
    /// Images/PNG, Images/JPG …
    pub split_by_format: bool,
    /// Images/2026-12 …
    pub month_folders: bool,
    /// Move loose top-level folders into "Folders".
    pub move_folders: bool,
    pub notify: bool,
    pub language: String,
    /// File names the user chose to keep where they are.
    pub ignored: Vec<String>,
    /// Extension (lowercase, no dot) → category id.
    pub custom_rules: BTreeMap<String, String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            root: dirs::download_dir().unwrap_or_else(|| dirs::home_dir().unwrap_or_default().join("Downloads")),
            auto_mode: false,
            split_by_format: false,
            month_folders: false,
            move_folders: true,
            notify: true,
            language: "ar".into(),
            ignored: Vec::new(),
            custom_rules: BTreeMap::new(),
        }
    }
}

#[derive(Serialize, Clone)]
pub struct Item {
    pub name: String,
    pub ext: String,
    pub category: String,
    pub size: u64,
    pub is_dir: bool,
    pub dest: String,
    pub ignored: bool,
}

#[derive(Serialize, Clone)]
pub struct CategorySummary {
    pub id: String,
    pub label: String,
    pub color: String,
    pub pending: usize,
    pub pending_size: u64,
    pub organized: usize,
}

#[derive(Serialize, Clone)]
pub struct ScanResult {
    pub root: String,
    pub root_name: String,
    pub pending: usize,
    pub pending_size: u64,
    pub organized: usize,
    pub skipped_recent: usize,
    pub categories: Vec<CategorySummary>,
    pub items: Vec<Item>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Move {
    pub from: PathBuf,
    pub to: PathBuf,
    pub category: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct RunRecord {
    pub id: u64,
    pub root: PathBuf,
    pub moves: Vec<Move>,
    pub failures: Vec<String>,
    pub automatic: bool,
    pub undone: bool,
}

const IN_PROGRESS: &[&str] = &["crdownload", "download", "part", "partial", "tmp", "opdownload"];
const IGNORED_NAMES: &[&str] = &[".ds_store", ".localized", "desktop.ini", "thumbs.db", "icon\r"];

struct Candidate {
    path: PathBuf,
    name: String,
    ext: String,
    category: &'static str,
    is_dir: bool,
    size: u64,
    modified: SystemTime,
}

pub fn now_millis() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn is_hidden(name: &str, _meta: &fs::Metadata) -> bool {
    // "~$report.docx" is the lock file Office keeps while a document is open — moving it breaks saving.
    if name.starts_with('.') || name.starts_with("~$") || IGNORED_NAMES.contains(&name.to_lowercase().as_str()) {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const HIDDEN: u32 = 0x2;
        const SYSTEM: u32 = 0x4;
        if _meta.file_attributes() & (HIDDEN | SYSTEM) != 0 {
            return true;
        }
    }
    false
}

/// Everything at the top level of the root that should move, plus how many were too fresh to touch.
fn candidates(settings: &Settings, settle: Duration, include_ignored: bool) -> (Vec<Candidate>, usize) {
    let ignored: HashSet<&str> = settings.ignored.iter().map(String::as_str).collect();
    let now = SystemTime::now();
    let mut out = Vec::new();
    let mut skipped_recent = 0;

    let Ok(entries) = fs::read_dir(&settings.root) else { return (out, 0) };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let Ok(meta) = entry.metadata() else { continue };
        if is_hidden(&name, &meta) || categories::is_category_folder(&name) {
            continue;
        }
        if !include_ignored && ignored.contains(name.as_str()) {
            continue;
        }
        let path = entry.path();
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if IN_PROGRESS.contains(&ext.as_str()) {
            continue;
        }

        let modified = meta.modified().unwrap_or(UNIX_EPOCH);
        let touched = modified.max(meta.created().unwrap_or(UNIX_EPOCH));
        if !settle.is_zero() && now.duration_since(touched).map(|d| d < settle).unwrap_or(true) {
            skipped_recent += 1;
            continue;
        }

        let is_dir = meta.is_dir();
        let category = if is_dir {
            if ext == "app" {
                INSTALLERS
            } else if settings.move_folders {
                FOLDERS
            } else {
                continue;
            }
        } else {
            categories::category_for_ext(&ext, &settings.custom_rules)
        };

        out.push(Candidate { path, name, ext, category, is_dir, size: if is_dir { 0 } else { meta.len() }, modified });
    }
    (out, skipped_recent)
}

fn destination(settings: &Settings, c: &Candidate) -> PathBuf {
    let mut dir = settings.root.join(c.category);
    if settings.split_by_format && (!c.is_dir || c.category == INSTALLERS) {
        dir.push(categories::format_folder(&c.ext));
    }
    if settings.month_folders && c.category != FOLDERS {
        let date: DateTime<Local> = c.modified.into();
        dir.push(date.format("%Y-%m").to_string());
    }
    dir.join(&c.name)
}

pub fn scan(settings: &Settings) -> ScanResult {
    scan_with(settings, Duration::from_secs(3))
}

/// `settle`: anything touched more recently than this is still downloading and is left out of the preview.
pub fn scan_with(settings: &Settings, settle: Duration) -> ScanResult {
    let (cands, skipped_recent) = candidates(settings, settle, true);
    let ignored: HashSet<&str> = settings.ignored.iter().map(String::as_str).collect();
    let mut per_cat: HashMap<&str, (usize, u64)> = HashMap::new();

    let mut items: Vec<Item> = cands
        .iter()
        .map(|c| {
            let is_ignored = ignored.contains(c.name.as_str());
            if !is_ignored {
                let e = per_cat.entry(c.category).or_default();
                e.0 += 1;
                e.1 += c.size;
            }
            let dest = destination(settings, c);
            let rel = dest.parent().and_then(|p| p.strip_prefix(&settings.root).ok()).map(|p| p.to_path_buf()).unwrap_or_default();
            Item {
                name: c.name.clone(),
                ext: c.ext.clone(),
                category: c.category.to_string(),
                size: c.size,
                is_dir: c.is_dir,
                dest: rel.to_string_lossy().replace('\\', "/"),
                ignored: is_ignored,
            }
        })
        .collect();
    items.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));

    let categories: Vec<CategorySummary> = CATEGORIES
        .iter()
        .map(|c| {
            let (pending, pending_size) = per_cat.get(c.id).copied().unwrap_or_default();
            CategorySummary {
                id: c.id.into(),
                label: c.label.into(),
                color: c.color.into(),
                pending,
                pending_size,
                organized: count_organized(&settings.root.join(c.id), if c.id == FOLDERS { 0 } else { 2 }),
            }
        })
        .collect();

    ScanResult {
        root: settings.root.to_string_lossy().to_string(),
        root_name: settings.root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
        pending: categories.iter().map(|c| c.pending).sum(),
        pending_size: categories.iter().map(|c| c.pending_size).sum(),
        organized: categories.iter().map(|c| c.organized).sum(),
        skipped_recent,
        categories,
        items,
    }
}

/// Grouping folders we create ourselves (PNG, 2026-12) count by their contents, not as one item.
fn is_grouping_folder(name: &str) -> bool {
    let b = name.as_bytes();
    let month = b.len() == 7 && b[4] == b'-' && b.iter().enumerate().all(|(i, ch)| i == 4 || ch.is_ascii_digit());
    let format = !name.contains('.') && name == name.to_uppercase() && name.chars().any(|c| c.is_alphabetic());
    month || format
}

fn count_organized(dir: &Path, depth: usize) -> usize {
    let Ok(entries) = fs::read_dir(dir) else { return 0 };
    entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let meta = e.metadata().ok()?;
            if is_hidden(&name, &meta) {
                return None;
            }
            if depth > 0 && meta.is_dir() && is_grouping_folder(&name) {
                Some(count_organized(&e.path(), depth - 1))
            } else {
                Some(1)
            }
        })
        .sum()
}

/// Moves everything that is ready. Name clashes get " (2)", " (3)"… — nothing is ever overwritten or deleted.
pub fn organize(settings: &Settings, settle: Duration, exclude: &HashSet<String>, automatic: bool) -> (RunRecord, usize) {
    let (cands, skipped_recent) = candidates(settings, settle, false);
    let mut moves = Vec::new();
    let mut failures = Vec::new();

    for c in cands.iter().filter(|c| !exclude.contains(&c.name)) {
        let wanted = destination(settings, c);
        let result = wanted
            .parent()
            .map(fs::create_dir_all)
            .unwrap_or(Ok(()))
            .and_then(|_| {
                let target = unique_path(&wanted);
                fs::rename(&c.path, &target).map(|_| target)
            });
        match result {
            Ok(to) => moves.push(Move { from: c.path.clone(), to, category: c.category.to_string() }),
            Err(e) => failures.push(format!("{}: {}", c.name, e)),
        }
    }

    let record = RunRecord { id: now_millis(), root: settings.root.clone(), moves, failures, automatic, undone: false };
    (record, skipped_recent)
}

/// Puts everything from a run back where it was. Returns how many items were restored.
pub fn undo(record: &RunRecord) -> usize {
    let mut restored = 0;
    let mut touched: HashSet<PathBuf> = HashSet::new();
    for m in record.moves.iter().rev() {
        if !m.to.exists() {
            continue;
        }
        if let Some(parent) = m.from.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let target = unique_path(&m.from);
        if fs::rename(&m.to, &target).is_ok() {
            restored += 1;
            if let Some(parent) = m.to.parent() {
                touched.insert(parent.to_path_buf());
            }
        }
    }
    // Clean up grouping folders the run created and left empty, deepest first, never the root itself.
    let mut folders: Vec<PathBuf> = touched.into_iter().collect();
    folders.sort_by_key(|p| std::cmp::Reverse(p.components().count()));
    for folder in folders {
        let mut dir = folder;
        while dir != record.root && dir.starts_with(&record.root) {
            if !remove_if_empty(&dir) {
                break;
            }
            match dir.parent() {
                Some(p) => dir = p.to_path_buf(),
                None => break,
            }
        }
    }
    restored
}

fn remove_if_empty(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else { return false };
    let leftovers: Vec<_> = entries.flatten().map(|e| e.file_name().to_string_lossy().to_lowercase()).collect();
    if leftovers.iter().all(|n| n == ".ds_store" || n == "desktop.ini") {
        fs::remove_dir_all(dir).is_ok()
    } else {
        false
    }
}

fn unique_path(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let dir = path.parent().unwrap_or(Path::new(""));
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let ext = path.extension().map(|e| e.to_string_lossy().to_string());
    (2..)
        .map(|n| match &ext {
            Some(ext) => dir.join(format!("{stem} ({n}).{ext}")),
            None => dir.join(format!("{stem} ({n})")),
        })
        .find(|p| !p.exists())
        .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"x").unwrap();
    }

    fn snapshot(root: &Path) -> Vec<String> {
        fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
            for e in fs::read_dir(dir).unwrap().flatten() {
                out.push(e.path().strip_prefix(root).unwrap().to_string_lossy().to_string());
                if e.path().is_dir() {
                    walk(&e.path(), root, out);
                }
            }
        }
        let mut out = Vec::new();
        walk(root, root, &mut out);
        out.sort();
        out
    }

    fn fixture() -> (tempfile::TempDir, Settings) {
        let tmp = tempfile::Builder::new().prefix("rattib").tempdir().unwrap();
        let root = tmp.path();
        for f in [
            "a.pdf", "b.PDF", "poster.psd", "big.psb", "logo.ai", "icon.svg", "photo.png", "shot.JPG", "pic.jpeg",
            "DSC.arw", "brush.abr", "font.ttf", "clip.mp4", "song.opus", "deck.pptx", "sheet.xlsx", "notes.txt",
            "arch.zip", "app.dmg", "setup.exe", "env.exr", "page.html", "noext", "loading.crdownload", ".hidden",
            "desktop.ini", "keep-me.pdf", "~$deck.pptx",
        ] {
            touch(&root.join(f));
        }
        touch(&root.join("Some Project/readme.txt"));
        touch(&root.join("Cool.app/Contents/x"));
        touch(&root.join("Images/photo.png")); // already organized, clashes by name
        let settings = Settings { root: root.to_path_buf(), ignored: vec!["keep-me.pdf".into()], ..Settings::default() };
        (tmp, settings)
    }

    #[test]
    fn organizes_and_undoes_exactly() {
        let (tmp, settings) = fixture();
        let before = snapshot(tmp.path());

        let scan = scan_with(&settings, Duration::ZERO);
        assert_eq!(scan.pending, 25, "{:?}", scan.items.iter().map(|i| &i.name).collect::<Vec<_>>());
        assert!(scan.items.iter().any(|i| i.name == "keep-me.pdf" && i.ignored));

        let (record, _) = organize(&settings, Duration::ZERO, &HashSet::new(), false);
        assert!(record.failures.is_empty(), "{:?}", record.failures);
        assert_eq!(record.moves.len(), 25);
        let root = tmp.path();
        assert!(root.join("Images/photo (2).png").exists());
        assert!(root.join("PDFs/b.PDF").exists());
        assert!(root.join("Installers/Cool.app").is_dir());
        assert!(root.join("Installers/setup.exe").exists());
        assert!(root.join("Folders/Some Project/readme.txt").exists());
        assert!(root.join("Other/noext").exists());
        assert!(root.join("loading.crdownload").exists());
        assert!(root.join("keep-me.pdf").exists());
        assert_eq!(scan_with(&settings, Duration::ZERO).pending, 0);

        assert_eq!(undo(&record), 25);
        assert_eq!(snapshot(root), before);
    }

    #[test]
    fn split_by_format_and_month() {
        let (tmp, mut settings) = fixture();
        let before = snapshot(tmp.path());
        settings.split_by_format = true;
        settings.month_folders = true;
        let month = Local::now().format("%Y-%m").to_string();
        let (record, _) = organize(&settings, Duration::ZERO, &HashSet::from(["a.pdf".to_string()]), false);
        let root = tmp.path();
        assert!(root.join(format!("Images/JPG/{month}/pic.jpeg")).exists());
        assert!(root.join(format!("Installers/APP/{month}/Cool.app")).is_dir());
        assert!(root.join("Folders/Some Project").is_dir());
        assert!(root.join("a.pdf").exists(), "excluded item stays put");
        assert_eq!(scan(&settings).categories.iter().find(|c| c.id == "Images").unwrap().organized, 4);
        undo(&record);
        assert_eq!(snapshot(root), before);
    }

    #[test]
    fn custom_rules_override() {
        let (tmp, mut settings) = fixture();
        settings.custom_rules.insert("txt".into(), "Code".into());
        let (record, _) = organize(&settings, Duration::ZERO, &HashSet::new(), false);
        assert!(tmp.path().join("Code/notes.txt").exists());
        undo(&record);
    }
}
