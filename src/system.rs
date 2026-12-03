//! Installed apps, the file index, clipboard watching and opening things.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, RwLock};
use std::time::Duration;

#[derive(Clone)]
pub struct AppEntry {
    pub name: String,
    pub path: PathBuf,
}

pub fn scan_apps() -> Vec<AppEntry> {
    let mut dirs: Vec<PathBuf> = vec![
        "/Applications".into(),
        "/Applications/Utilities".into(),
        "/System/Applications".into(),
        "/System/Applications/Utilities".into(),
        "/System/Library/CoreServices/Applications".into(),
    ];
    if let Some(h) = dirs::home_dir() {
        dirs.push(h.join("Applications"));
    }
    // apps that live on their own outside those folders
    let singles: Vec<PathBuf> = vec!["/System/Library/CoreServices/Finder.app".into()];
    apps_in(&dirs, &singles)
}

/// The apps in `dirs` and in their plain subfolders (suites like "Adobe Photoshop 2025/"), plus
/// `singles` that exist. The first app of a name wins.
pub(crate) fn apps_in(dirs: &[PathBuf], singles: &[PathBuf]) -> Vec<AppEntry> {
    let is_app = |p: &std::path::Path| p.extension().is_some_and(|x| x == "app");
    let mut found: Vec<PathBuf> = singles.iter().filter(|p| p.exists()).cloned().collect();
    for d in dirs {
        let Ok(rd) = std::fs::read_dir(d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if is_app(&p) {
                found.push(p);
            } else if e.file_type().is_ok_and(|t| t.is_dir()) && !dirs.contains(&p) {
                if let Ok(sub) = std::fs::read_dir(&p) {
                    found.extend(sub.flatten().map(|e| e.path()).filter(|p| is_app(p)));
                }
            }
        }
    }
    let mut out: Vec<AppEntry> = vec![];
    for p in found {
        let name = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        if !out.iter().any(|a| a.name == name) {
            out.push(AppEntry { name, path: p });
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

pub struct FileEntry {
    pub name: String,
    pub lower: String,
    pub path: PathBuf,
    pub is_dir: bool,
    /// 0 = Desktop, Documents or Downloads; 1 = Applications; 2 = anywhere else in the home folder.
    pub place: u8,
    pub depth: u8,
}

/// Folder names never walked into (file-search ignore defaults, plus all of ~/Library).
const SKIP_DIRS: &[&str] = &[
    "node_modules", "tmp", "temp", "Cache", "Caches", "cache", "caches", "Library",
    // build output and package caches: thousands of names nobody searches for
    "target", "vendor", "Pods", "DerivedData", "__pycache__", "site-packages", "bower_components",
];
/// Folders under home skipped by path (relative to home).
const SKIP_HOME_PATHS: &[&str] = &["go/pkg", "go/bin", "miniconda3", "anaconda3", "opt/homebrew"];
const MAX_FILES: usize = 400_000;
const MAX_DEPTH: usize = 12;

#[derive(Clone)]
pub struct FileIndex {
    pub entries: Arc<RwLock<Vec<FileEntry>>>,
    pub done: Arc<RwLock<bool>>,
}

impl FileIndex {
    /// An index with nothing in it and no scan running: tests, and first launch until setup is done.
    pub fn empty() -> FileIndex {
        FileIndex { entries: Arc::new(RwLock::new(vec![])), done: Arc::new(RwLock::new(true)) }
    }

    pub fn start() -> FileIndex {
        let idx = FileIndex { entries: Arc::new(RwLock::new(vec![])), done: Arc::new(RwLock::new(false)) };
        let me = idx.clone();
        std::thread::spawn(move || {
            let mut roots: Vec<PathBuf> = vec![];
            let home = dirs::home_dir().unwrap_or_default();
            let favourites: Vec<PathBuf> = ["Desktop", "Documents", "Downloads"].iter().map(|d| home.join(d)).collect();
            let skip_paths: Vec<PathBuf> = SKIP_HOME_PATHS.iter().map(|d| home.join(d)).collect();
            if !home.as_os_str().is_empty() {
                roots.push(home.clone());
            }
            roots.push("/Applications".into());
            let mut batch = vec![];
            let mut stack: Vec<(PathBuf, usize)> = roots.into_iter().map(|r| (r, 0)).collect();
            let mut count = 0;
            while let Some((dir, depth)) = stack.pop() {
                let Ok(rd) = std::fs::read_dir(&dir) else { continue };
                for e in rd.flatten() {
                    let name = e.file_name().to_string_lossy().into_owned();
                    if name.starts_with('.') || name.ends_with(".tmp") || name.ends_with(".temp") {
                        continue;
                    }
                    let Ok(ft) = e.file_type() else { continue };
                    if ft.is_symlink() {
                        continue;
                    }
                    let is_dir = ft.is_dir();
                    let path = e.path();
                    let package = is_dir && (name.ends_with(".app") || name.ends_with(".bundle") || name.ends_with(".photoslibrary"));
                    if is_dir && !package && depth < MAX_DEPTH && !SKIP_DIRS.contains(&name.as_str()) && !skip_paths.contains(&path) {
                        stack.push((path.clone(), depth + 1));
                    }
                    let place = if favourites.iter().any(|f| path.starts_with(f)) {
                        0
                    } else if path.starts_with("/Applications") {
                        1
                    } else {
                        2
                    };
                    batch.push(FileEntry { lower: name.to_lowercase(), name, path, is_dir, place, depth: depth.min(255) as u8 });
                    count += 1;
                }
                if batch.len() > 5000 {
                    me.entries.write().unwrap().append(&mut batch);
                }
                if count > MAX_FILES {
                    break;
                }
            }
            me.entries.write().unwrap().append(&mut batch);
            *me.done.write().unwrap() = true;
        });
        idx
    }

    /// Best matches for a name query: exact, then starts-with, then word start, then contains.
    pub fn search(&self, q: &str, limit: usize) -> Vec<(String, PathBuf, bool)> {
        let q = q.trim().to_lowercase();
        if q.is_empty() {
            return vec![];
        }
        let entries = self.entries.read().unwrap();
        let mut hits: Vec<(u8, usize, &FileEntry)> = entries
            .iter()
            .filter_map(|e| {
                let pos = e.lower.find(&q)?;
                let tier = if e.lower == q {
                    0
                } else if pos == 0 {
                    1
                } else if !e.lower.as_bytes()[pos - 1].is_ascii_alphanumeric() {
                    2
                } else {
                    3
                };
                Some((tier, e.name.len(), e))
            })
            .collect();
        // match quality, then the folders people keep their files in, then shallower paths
        hits.sort_by(|a, b| {
            a.0.cmp(&b.0).then(a.2.place.cmp(&b.2.place)).then(a.2.depth.cmp(&b.2.depth)).then(a.1.cmp(&b.1))
        });
        hits.into_iter().take(limit).map(|(_, _, e)| (e.name.clone(), e.path.clone(), e.is_dir)).collect()
    }

    pub fn count(&self) -> usize {
        self.entries.read().map(|e| e.len()).unwrap_or(0)
    }
}

/// Watches the system clipboard and sends each new text.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn watch_clipboard(ctx: eframe::egui::Context) -> Receiver<String> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let Ok(mut cb) = arboard::Clipboard::new() else { return };
        let mut last = cb.get_text().unwrap_or_default();
        loop {
            std::thread::sleep(Duration::from_millis(500));
            if let Ok(t) = cb.get_text() {
                if t != last {
                    last = t.clone();
                    if tx.send(t).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            }
        }
    });
    rx
}

/// Opens anything `open` accepts: a URL, an app name, or a path.
pub fn open(t: impl AsRef<std::ffi::OsStr>) {
    let _ = Command::new("open").arg(t.as_ref()).spawn();
}

pub fn reveal(p: &Path) {
    let _ = Command::new("open").arg("-R").arg(p).spawn();
}

pub fn home_relative(p: &Path) -> String {
    if let Some(h) = dirs::home_dir() {
        if let Ok(r) = p.strip_prefix(&h) {
            return format!("~/{}", r.display());
        }
    }
    p.display().to_string()
}
