//! Saved data (notes, snippets, quicklinks, clipboard history, ranking) and the ranking math.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone)]
pub struct ClipEntry {
    pub text: String,
    pub copied_at: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Note {
    pub id: String,
    pub body: String,
    pub created: i64,
    pub modified: i64,
}

impl Note {
    pub fn title(&self) -> String {
        let line = self.body.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
        let t = line.trim().trim_start_matches('#').trim();
        if t.is_empty() {
            "Untitled".into()
        } else {
            t.chars().take(60).collect()
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Snippet {
    pub id: String,
    pub name: String,
    pub text: String,
    pub keyword: String,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Quicklink {
    pub id: String,
    pub name: String,
    pub link: String,
}

/// Clipboard retention choices (mechanics sheet: clipboard keep history).
pub const RETENTION: [(&str, &str, i64); 9] = [
    ("5m", "5 Minutes", 300),
    ("60m", "1 Hour", 3600),
    ("P1D", "1 Day", 86_400),
    ("P1W", "1 Week", 604_800),
    ("P1M", "1 Month", 2_629_746),
    ("P3M", "3 Months", 7_889_238),
    ("P6M", "6 Months", 15_778_476),
    ("P1Y", "1 Year", 31_556_952),
    ("unlimited", "Unlimited", i64::MAX),
];

fn default_retention() -> String {
    "P1W".into()
}

/// Everything Settings can change. Missing fields take their defaults, so older data files load.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Prefs {
    /// Where the line opens: false = centre of the screen, true = upper third.
    pub upper_third: bool,
    pub show_hints: bool,
    pub show_aliases: bool,
    pub rem_px: f64,
    pub work_hours: f64,
    /// Skip copies marked private or transient (password managers).
    pub skip_private: bool,
    /// Return on a clipboard entry pastes into the app behind (true) or only copies (false).
    pub paste_on_return: bool,
    pub inner_gap: f64,
    pub outer_gap: f64,
    pub step: f64,
    pub almost: f64,
    pub cycle_sizes: bool,
    /// The icon in the menu bar, with Open, Settings and Quit.
    pub menu_bar: bool,
    /// Look for a new version every few hours, and offer it on the line.
    pub check_updates: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            upper_third: true,
            show_hints: true,
            show_aliases: true,
            rem_px: 16.0,
            work_hours: 8.0,
            skip_private: true,
            paste_on_return: true,
            inner_gap: 0.0,
            outer_gap: 0.0,
            step: 32.0,
            almost: 0.9,
            cycle_sizes: true,
            menu_bar: true,
            check_updates: true,
        }
    }
}

/// Default system-wide shortcuts, by command id.
pub fn default_hotkeys() -> HashMap<String, String> {
    [("toggle", "cmd+space"), ("cmd.clipboard", "alt+cmd+v"), ("cmd.emoji", "ctrl+cmd+space")]
        .into_iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

#[derive(Serialize, Deserialize, Default)]
pub struct Data {
    #[serde(default)]
    pub frecency: HashMap<String, f64>,
    #[serde(default)]
    pub clipboard: Vec<ClipEntry>,
    #[serde(default)]
    pub notes: Vec<Note>,
    #[serde(default)]
    pub snippets: Vec<Snippet>,
    #[serde(default)]
    pub quicklinks: Vec<Quicklink>,
    #[serde(default)]
    pub seeded: bool,
    #[serde(default = "default_retention")]
    pub clipboard_keep: String,
    #[serde(default)]
    pub prefs: Prefs,
    /// Command id → alias typed in the line (overrides the built-in ones).
    #[serde(default)]
    pub aliases: HashMap<String, String>,
    /// Command id ("toggle", "cmd.clipboard", "window.leftHalf"…) → shortcut such as "alt+cmd+v".
    #[serde(default = "default_hotkeys")]
    pub hotkeys: HashMap<String, String>,
    /// Module command ids switched off in Settings › Modules.
    #[serde(default)]
    pub disabled: Vec<String>,
    /// The first-run setup has been finished or skipped.
    #[serde(default)]
    pub onboarded: bool,
}

pub fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

fn path() -> PathBuf {
    let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("Wispbar").join("data.json")
}

impl Data {
    pub fn load() -> Data {
        Data::from_json(&std::fs::read_to_string(path()).unwrap_or_default())
    }

    /// Reads saved data, filling in whatever an older version didn't write. Unreadable data starts fresh.
    pub fn from_json(s: &str) -> Data {
        // "{}" rather than Default: serde's field defaults (shortcuts, retention) apply to new installs too
        let mut d: Data = serde_json::from_str(s).or_else(|_| serde_json::from_str("{}")).expect("empty data parses");
        if d.clipboard_keep.is_empty() {
            d.clipboard_keep = default_retention();
        }
        if !d.seeded {
            d.seed();
        }
        d.prune_clipboard();
        d
    }

    pub fn save(&self) {
        let p = path();
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let tmp = p.with_extension("tmp");
            if std::fs::write(&tmp, s).is_ok() {
                let _ = std::fs::rename(tmp, p);
            }
        }
    }

    fn seed(&mut self) {
        self.seeded = true;
        let t = now();
        self.snippets = vec![
            Snippet { id: new_id(), name: "Sign-off".into(), keyword: "!bye".into(), text: "Kind regards,\nYour Name".into() },
            Snippet { id: new_id(), name: "Today".into(), keyword: "!date".into(), text: "{date}".into() },
            Snippet {
                id: new_id(),
                name: "Meeting Notes".into(),
                keyword: "!mtg".into(),
                text: "# Meeting {date}\n\nAttendees:\n- {cursor}\n\nNotes:\n".into(),
            },
            Snippet { id: new_id(), name: "New ID".into(), keyword: "!id".into(), text: "{uuid}".into() },
        ];
        self.quicklinks = vec![
            Quicklink { id: new_id(), name: "Search the Web".into(), link: "https://duckduckgo.com/?q={argument name=\"query\"}".into() },
            Quicklink { id: new_id(), name: "Search Maps".into(), link: "https://www.openstreetmap.org/search?query={argument name=\"place\"}".into() },
            Quicklink { id: new_id(), name: "Downloads Folder".into(), link: "~/Downloads".into() },
        ];
        self.notes = vec![Note {
            id: new_id(),
            body: "# Welcome\n\nNotes are saved as you type.\n\n- Press Enter on a note to edit it\n- Press Esc to go back\n".into(),
            created: t,
            modified: t,
        }];
    }

    pub fn retention_secs(&self) -> i64 {
        RETENTION.iter().find(|r| r.0 == self.clipboard_keep).map(|r| r.2).unwrap_or(604_800)
    }

    pub fn prune_clipboard(&mut self) {
        let keep = self.retention_secs();
        let t = now();
        self.clipboard.retain(|c| keep == i64::MAX || t - c.copied_at <= keep);
    }

    /// Adds a copied text to history; an identical earlier entry moves to the top.
    pub fn add_clip(&mut self, text: String) -> bool {
        if text.trim().is_empty() {
            return false;
        }
        if self.clipboard.first().map(|c| c.text == text).unwrap_or(false) {
            return false;
        }
        self.clipboard.retain(|c| c.text != text);
        self.clipboard.insert(0, ClipEntry { text, copied_at: now() });
        self.prune_clipboard();
        true
    }

    pub fn visit(&mut self, id: &str) {
        let t = now() as f64;
        let old = self.frecency.get(id).copied();
        self.frecency.insert(id.to_string(), frecency::visit(old, t));
    }

    pub fn score(&self, id: &str) -> f64 {
        let t = now() as f64;
        self.frecency.get(id).map(|d| frecency::score(*d, t)).unwrap_or(0.0)
    }
}

/// Ranking: the stored value is a "frecency date"; its weight halves every 10 days.
pub mod frecency {
    /// Added to "now" for a fresh visit: 10 days x log2(100) seconds.
    pub const VISIT_BOOST: f64 = 5_740_291.747_965_364;
    pub const DAY: f64 = 86_400.0;
    /// ln(2) / 10 days.
    pub const DECAY_PER_DAY: f64 = std::f64::consts::LN_2 / 10.0;
    /// Upper bound of the exponent.
    pub const EXP_CAP: f64 = 709.782_712_893_384;

    pub fn score(date: f64, now: f64) -> f64 {
        let x = ((date - now) / DAY * DECAY_PER_DAY).min(EXP_CAP);
        x.exp().max(1.0)
    }

    /// The old weight (decayed to now) plus a fresh visit's 100.
    pub fn visit(old: Option<f64>, now: f64) -> f64 {
        match old {
            None => now + VISIT_BOOST,
            Some(d) => {
                let s = score(d, now) + 100.0;
                now + 10.0 * DAY * s.log2()
            }
        }
    }
}

/// Fills snippet placeholders. Returns the text and where the cursor should land.
pub fn expand_snippet(text: &str, clips: &[ClipEntry], snippets: &[Snippet], depth: u8) -> (String, Option<usize>) {
    let mut out = String::new();
    let mut cursor = None;
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start..];
        let Some(end) = after.find('}') else {
            out.push_str(after);
            rest = "";
            break;
        };
        let inner = &after[1..end];
        let (name, attrs) = match inner.find(' ') {
            Some(i) => (&inner[..i], &inner[i + 1..]),
            None => (inner, ""),
        };
        let attr = |key: &str| -> Option<String> {
            let pat = format!("{key}=");
            let i = attrs.find(&pat)?;
            let v = &attrs[i + pat.len()..];
            if let Some(v) = v.strip_prefix('"') {
                Some(v[..v.find('"').unwrap_or(v.len())].to_string())
            } else {
                Some(v.split_whitespace().next().unwrap_or("").to_string())
            }
        };
        let local = chrono::Local::now();
        let replacement: Option<String> = match name {
            "clipboard" => {
                let off: usize = attr("offset").and_then(|v| v.parse().ok()).unwrap_or(0);
                Some(clips.get(off).map(|c| c.text.clone()).unwrap_or_default())
            }
            "cursor" => {
                cursor = Some(out.len());
                Some(String::new())
            }
            "date" | "time" | "datetime" => Some(match attr("format") {
                Some(f) => local.format(&java_to_chrono(&f)).to_string(),
                None => match name {
                    "date" => local.format("%-d %b %Y").to_string(),
                    "time" => local.format("%H:%M").to_string(),
                    _ => local.format("%-d %b %Y at %H:%M").to_string(),
                },
            }),
            "uuid" => Some(uuid::Uuid::new_v4().to_string()),
            "argument" => Some(attr("default").unwrap_or_default()),
            "snippet" if depth < 2 => attr("name").and_then(|n| {
                snippets
                    .iter()
                    .find(|s| s.name.eq_ignore_ascii_case(&n))
                    .map(|s| expand_snippet(&s.text, clips, snippets, depth + 1).0)
            }),
            _ => None,
        };
        match replacement {
            Some(r) => out.push_str(&r),
            None => out.push_str(&after[..=end]),
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    (out, cursor)
}

/// Converts a date pattern like "yyyy-MM-dd HH:mm" into chrono's format.
fn java_to_chrono(f: &str) -> String {
    let chars: Vec<char> = f.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let mut n = 1;
        while i + n < chars.len() && chars[i + n] == c {
            n += 1;
        }
        let piece = match (c, n) {
            ('y', 2) => "%y".to_string(),
            ('y', _) => "%Y".to_string(),
            ('M', 1) => "%-m".to_string(),
            ('M', 2) => "%m".to_string(),
            ('M', 3) => "%b".to_string(),
            ('M', _) => "%B".to_string(),
            ('d', 1) => "%-d".to_string(),
            ('d', _) => "%d".to_string(),
            ('H', 1) => "%-H".to_string(),
            ('H', _) => "%H".to_string(),
            ('h', 1) => "%-I".to_string(),
            ('h', _) => "%I".to_string(),
            ('m', _) => "%M".to_string(),
            ('s', _) => "%S".to_string(),
            ('a', _) => "%p".to_string(),
            ('E', 1..=3) => "%a".to_string(),
            ('E', _) => "%A".to_string(),
            ('%', _) => "%%".repeat(n),
            _ => std::iter::repeat(c).take(n).collect(),
        };
        out.push_str(&piece);
        i += n;
    }
    out
}

/// Percent-encodes a value for a URL.
pub fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// The argument name a quicklink asks for, if any.
pub fn quicklink_argument(link: &str) -> Option<String> {
    if link.contains("{query}") || link.contains("{argument}") {
        return Some("Query".into());
    }
    let i = link.find("{argument")?;
    let rest = &link[i..];
    let name = rest.find("name=\"").map(|j| {
        let v = &rest[j + 6..];
        v[..v.find('"').unwrap_or(v.len())].to_string()
    });
    Some(name.unwrap_or_else(|| "Query".into()))
}

/// Fills a quicklink's placeholders with the given value.
pub fn fill_quicklink(link: &str, value: &str) -> String {
    let web = link.starts_with("http://") || link.starts_with("https://");
    let v = if web { url_encode(value) } else { value.to_string() };
    let mut out = link.replace("{query}", &v).replace("{argument}", &v);
    while let Some(i) = out.find("{argument") {
        let end = out[i..].find('}').map(|e| i + e + 1).unwrap_or(out.len());
        out.replace_range(i..end, &v);
    }
    if let Some(rest) = out.strip_prefix("~/") {
        if let Some(h) = dirs::home_dir() {
            out = h.join(rest).to_string_lossy().into_owned();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_visit_scores_100() {
        let t = 1_700_000_000.0;
        let d = frecency::visit(None, t);
        assert!((frecency::score(d, t) - 100.0).abs() < 1e-6);
        // ten days later it is worth half
        assert!((frecency::score(d, t + 10.0 * 86_400.0) - 50.0).abs() < 1e-6);
    }

    #[test]
    fn snippet_placeholders() {
        let clips = vec![ClipEntry { text: "hello".into(), copied_at: 0 }];
        let (s, c) = expand_snippet("a {clipboard} {cursor}b {argument name=\"x\" default=\"y\"}", &clips, &[], 0);
        assert_eq!(s, "a hello b y");
        assert_eq!(c, Some(8));
    }

    #[test]
    fn quicklink_fill() {
        assert_eq!(fill_quicklink("https://x.com/?q={argument name=\"q\"}", "a b"), "https://x.com/?q=a%20b");
        assert_eq!(quicklink_argument("https://x.com/?q={argument name=\"q\"}").as_deref(), Some("q"));
        // Everything after the placeholder survives, which the old hand-built preview dropped.
        assert_eq!(fill_quicklink("https://x.com/search?q={query}&lang=en", "rust"), "https://x.com/search?q=rust&lang=en");
        // Files and folders are not URL-encoded: `my app` is the path that opens.
        assert_eq!(fill_quicklink("/Applications/my app.app", ""), "/Applications/my app.app");
    }
}
