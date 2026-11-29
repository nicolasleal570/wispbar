//! Window management: the layout table, the geometry, and talking to macOS.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct R {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl R {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> R {
        R { x, y, w, h }
    }
    fn center(&self) -> (f64, f64) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    fn contains(&self, p: (f64, f64)) -> bool {
        p.0 >= self.x && p.0 < self.x + self.w && p.1 >= self.y && p.1 < self.y + self.h
    }
    fn inset(&self, d: f64) -> R {
        R::new(self.x + d, self.y + d, (self.w - 2.0 * d).max(1.0), (self.h - 2.0 * d).max(1.0))
    }
    fn close(&self, o: &R) -> bool {
        (self.x - o.x).abs() < 3.0 && (self.y - o.y).abs() < 3.0 && (self.w - o.w).abs() < 3.0 && (self.h - o.h).abs() < 3.0
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Anchor {
    TL,
    TC,
    TR,
    CL,
    C,
    CR,
    BL,
    BC,
    BR,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// Anchor + width % + height % + x/y offset %.
    Layout(Anchor, f64, f64, f64, f64),
    Maximize,
    AlmostMaximize,
    ReasonableSize,
    Center,
    MaxHeight,
    MaxWidth,
    Smaller,
    Larger,
    Move(Dir),
    Nudge(Dir),
    Display(i32),
    Restore,
}

pub struct WinCmd {
    pub key: &'static str,
    pub title: &'static str,
    pub desc: &'static str,
    pub kind: Kind,
}

#[derive(Clone, Copy)]
pub struct Settings {
    pub inner_gap: f64,
    pub outer_gap: f64,
    pub step: f64,
    pub almost: f64,
    pub cycle_sizes: bool,
}

static LIVE: std::sync::RwLock<Settings> = std::sync::RwLock::new(SETTINGS);

/// Settings › Windows: gaps, step, Almost Maximize and cycling, used by every command run after this.
pub fn set_settings(s: Settings) {
    if let Ok(mut l) = LIVE.write() {
        *l = s;
    }
}

fn live() -> Settings {
    LIVE.read().map(|s| *s).unwrap_or(SETTINGS)
}

/// Remembers the last frames for Restore and cycling when a command runs from a hotkey.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
static HOTKEY_STATE: std::sync::Mutex<Option<State>> = std::sync::Mutex::new(None);

/// Runs window command `i` for a system-wide shortcut (the launcher is hidden). Blocking.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn run_from_hotkey(i: usize) {
    let cmds = commands();
    let Some(cmd) = cmds.get(i) else { return };
    if let Ok(mut st) = HOTKEY_STATE.lock() {
        let st = st.get_or_insert_with(State::default);
        let _ = execute(cmd, st);
    }
}

/// Defaults from the mechanics sheet.
pub const SETTINGS: Settings = Settings { inner_gap: 0.0, outer_gap: 0.0, step: 32.0, almost: 0.9, cycle_sizes: true };
/// Reasonable Size: 60% of the screen, at most 1024 x 900.
pub const REASONABLE: (f64, f64, f64) = (0.6, 1024.0, 900.0);
/// Make Smaller stops at 25% of the screen.
pub const SMALLEST: f64 = 0.25;

macro_rules! lay {
    ($k:expr, $t:expr, $d:expr, $a:ident, $w:expr, $h:expr) => {
        WinCmd { key: $k, title: $t, desc: $d, kind: Kind::Layout(Anchor::$a, $w, $h, 0.0, 0.0) }
    };
    ($k:expr, $t:expr, $d:expr, $a:ident, $w:expr, $h:expr, $xo:expr, $yo:expr) => {
        WinCmd { key: $k, title: $t, desc: $d, kind: Kind::Layout(Anchor::$a, $w, $h, $xo, $yo) }
    };
}

pub fn commands() -> Vec<WinCmd> {
    use Kind::*;
    vec![
        lay!("leftHalf", "Left Half", "Resize focused window to the left half of the screen.", CL, 50.0, 100.0),
        lay!("rightHalf", "Right Half", "Resize focused window to the right half of the screen.", CR, 50.0, 100.0),
        lay!("topHalf", "Top Half", "Resize focused window to the top half of the screen.", TC, 100.0, 50.0),
        lay!("bottomHalf", "Bottom Half", "Resize focused window to the bottom half of the screen.", BC, 100.0, 50.0),
        lay!("centerHalf", "Center Half", "Resize focused window to the half of the screen and center.", C, 50.0, 100.0),
        WinCmd { key: "maximize", title: "Maximize", desc: "Maximize focused window to fit the screen.", kind: Maximize },
        WinCmd { key: "maximizeAlmost", title: "Almost Maximize", desc: "Maximize focused window to almost fit the screen.", kind: AlmostMaximize },
        WinCmd { key: "maximizeHeight", title: "Maximize Height", desc: "Maximize height of focused window to fit the screen.", kind: MaxHeight },
        WinCmd { key: "maximizeWidth", title: "Maximize Width", desc: "Maximize width of focused window to fit the screen.", kind: MaxWidth },
        WinCmd { key: "reasonableSize", title: "Reasonable Size", desc: "Resize focused window to 60% of the screen (Maximum: 1024x900).", kind: ReasonableSize },
        WinCmd { key: "center", title: "Center", desc: "Center focused window in screen.", kind: Center },
        WinCmd { key: "restore", title: "Restore", desc: "Restore focused window to its last position.", kind: Restore },
        lay!("firstThird", "First Third", "Resize focused window to the first third of the screen.", CL, 33.0, 100.0),
        lay!("centerThird", "Center Third", "Resize focused window to the center third of the screen.", C, 33.0, 100.0),
        lay!("lastThird", "Last Third", "Resize focused window to the last third of the screen.", CR, 33.0, 100.0),
        lay!("firstTwoThird", "First Two Thirds", "Resize focused window to the first two thirds of the screen.", CL, 67.0, 100.0),
        lay!("centerTwoThird", "Center Two Thirds", "Resize focused window to the center two thirds of the screen.", C, 67.0, 100.0),
        lay!("lastTwoThird", "Last Two Thirds", "Resize focused window to the last two thirds of the screen.", CR, 67.0, 100.0),
        lay!("firstThreeFourth", "First Three Fourths", "Resize focused window to the first three fourths of the screen.", CL, 75.0, 100.0),
        lay!("centerThreeFourth", "Center Three Fourths", "Resize focused window to the center three fourths of the screen.", C, 75.0, 100.0),
        lay!("lastThreeFourth", "Last Three Fourths", "Resize focused window to the last three fourths of the screen.", CR, 75.0, 100.0),
        lay!("topThird", "Top Third", "Resize focused window to the top third of the screen.", TC, 100.0, 33.0),
        lay!("middleThird", "Middle Third", "Resize focused window to the vertical middle third of the screen.", C, 100.0, 33.0),
        lay!("bottomThird", "Bottom Third", "Resize focused window to the bottom third of the screen.", BC, 100.0, 33.0),
        lay!("topTwoThird", "Top Two Thirds", "Resize focused window to the top two thirds of the screen.", TC, 100.0, 67.0),
        lay!("bottomTwoThird", "Bottom Two Thirds", "Resize focused window to the bottom two thirds of the screen.", BC, 100.0, 67.0),
        lay!("topThreeFourth", "Top Three Fourths", "Resize focused window to the top three fourths of the screen.", TC, 100.0, 75.0),
        lay!("bottomThreeFourth", "Bottom Three Fourths", "Resize focused window to the bottom three fourths of the screen.", BC, 100.0, 75.0),
        lay!("topCenterTwoThird", "Top Center Two Thirds", "Resize focused window to the top center two thirds of the screen.", TC, 67.0, 67.0),
        lay!("bottomCenterTwoThird", "Bottom Center Two Thirds", "Resize focused window to the bottom center two thirds of the screen.", BC, 67.0, 67.0),
        lay!("firstFourth", "First Fourth", "Resize focused window to the first fourth of the screen.", CL, 25.0, 100.0),
        lay!("secondFourth", "Second Fourth", "Resize focused window to the second fourth of the screen.", CL, 25.0, 100.0, 25.0, 0.0),
        lay!("thirdFourth", "Third Fourth", "Resize focused window to the third fourth of the screen.", CL, 25.0, 100.0, 50.0, 0.0),
        lay!("lastFourth", "Last Fourth", "Resize focused window to the last fourth of the screen.", CR, 25.0, 100.0),
        lay!("topFirstFourth", "Top First Fourth", "Resize focused window to the top first fourth of the screen.", TC, 100.0, 25.0),
        lay!("topSecondFourth", "Top Second Fourth", "Resize focused window to the top second fourth of the screen.", TC, 100.0, 25.0, 0.0, 25.0),
        lay!("topThirdFourth", "Top Third Fourth", "Resize focused window to the top third fourth of the screen.", TC, 100.0, 25.0, 0.0, 50.0),
        lay!("topLastFourth", "Top Last Fourth", "Resize focused window to the top last fourth of the screen.", BC, 100.0, 25.0),
        lay!("topLeftQuarter", "Top Left Quarter", "Resize focused window to the top left quarter of the screen.", TL, 50.0, 50.0),
        lay!("topRightQuarter", "Top Right Quarter", "Resize focused window to the top right quarter of the screen.", TR, 50.0, 50.0),
        lay!("bottomLeftQuarter", "Bottom Left Quarter", "Resize focused window to the bottom left quarter of the screen.", BL, 50.0, 50.0),
        lay!("bottomRightQuarter", "Bottom Right Quarter", "Resize focused window to the bottom right quarter of the screen.", BR, 50.0, 50.0),
        lay!("topLeftSixth", "Top Left Sixth", "Resize focused window to the top left sixth of the screen.", TL, 33.0, 50.0),
        lay!("topCenterSixth", "Top Center Sixth", "Resize focused window to the top center sixth of the screen.", TC, 33.0, 50.0),
        lay!("topRightSixth", "Top Right Sixth", "Resize focused window to the top right sixth of the screen.", TR, 33.0, 50.0),
        lay!("bottomLeftSixth", "Bottom Left Sixth", "Resize focused window to the bottom left sixth of the screen.", BL, 33.0, 50.0),
        lay!("bottomCenterSixth", "Bottom Center Sixth", "Resize focused window to the bottom center sixth of the screen.", BC, 33.0, 50.0),
        lay!("bottomRightSixth", "Bottom Right Sixth", "Resize focused window to the bottom right sixth of the screen.", BR, 33.0, 50.0),
        WinCmd { key: "moveLeft", title: "Move Left", desc: "Move focused window to the left edge of the screen.", kind: Move(Dir::Left) },
        WinCmd { key: "moveRight", title: "Move Right", desc: "Move focused window to the right edge of the screen.", kind: Move(Dir::Right) },
        WinCmd { key: "moveUp", title: "Move Top", desc: "Move focused window to the top edge of the screen.", kind: Move(Dir::Up) },
        WinCmd { key: "moveDown", title: "Move Bottom", desc: "Move focused window to the bottom edge of the screen.", kind: Move(Dir::Down) },
        WinCmd { key: "makeSmaller", title: "Make Smaller", desc: "Decrease the focused window until it reaches 25% of the screen.", kind: Smaller },
        WinCmd { key: "makeLarger", title: "Make Larger", desc: "Increase the focused window until it reaches the screen size.", kind: Larger },
        WinCmd { key: "nudgeLeft", title: "Nudge Left", desc: "Move the focused window a few pixels to the left.", kind: Nudge(Dir::Left) },
        WinCmd { key: "nudgeRight", title: "Nudge Right", desc: "Move the focused window a few pixels to the right.", kind: Nudge(Dir::Right) },
        WinCmd { key: "nudgeUp", title: "Nudge Up", desc: "Move the focused window a few pixels up.", kind: Nudge(Dir::Up) },
        WinCmd { key: "nudgeDown", title: "Nudge Down", desc: "Move the focused window a few pixels down.", kind: Nudge(Dir::Down) },
        WinCmd { key: "previousDisplay", title: "Move to Previous Display", desc: "Move focused window to the previous display.", kind: Display(-1) },
        WinCmd { key: "nextDisplay", title: "Move to Next Display", desc: "Move focused window to the next display.", kind: Display(1) },
    ]
}

/// The table stores "33" and "67"; we read them as exact thirds so three windows tile without a gap.
fn frac(p: f64) -> f64 {
    if (p - 33.0).abs() < 0.01 {
        1.0 / 3.0
    } else if (p - 67.0).abs() < 0.01 {
        2.0 / 3.0
    } else {
        p / 100.0
    }
}

/// Places a region on `area` and pulls in the edges that don't touch the screen by half the window gap.
pub fn place(area: R, a: Anchor, wf: f64, hf: f64, xo: f64, yo: f64, inner_gap: f64) -> R {
    use Anchor::*;
    let w = area.w * wf;
    let h = area.h * hf;
    let x = match a {
        TL | CL | BL => area.x + area.w * xo,
        TC | C | BC => area.x + (area.w - w) / 2.0 + area.w * xo,
        TR | CR | BR => area.x + area.w - w,
    };
    let y = match a {
        TL | TC | TR => area.y + area.h * yo,
        CL | C | CR => area.y + (area.h - h) / 2.0 + area.h * yo,
        BL | BC | BR => area.y + area.h - h,
    };
    let mut r = R::new(x, y, w, h);
    let g = inner_gap / 2.0;
    if g > 0.0 {
        if (r.x - area.x).abs() > 1.0 {
            r.x += g;
            r.w -= g;
        }
        if (r.x + r.w - area.x - area.w).abs() > 1.0 {
            r.w -= g;
        }
        if (r.y - area.y).abs() > 1.0 {
            r.y += g;
            r.h -= g;
        }
        if (r.y + r.h - area.y - area.h).abs() > 1.0 {
            r.h -= g;
        }
    }
    r
}

#[derive(Default)]
pub struct State {
    /// Frame before the last command, per app (for Restore).
    pub previous: std::collections::HashMap<String, R>,
    /// Last half command: (app, key, frame it produced, cycle step).
    pub cycle: Option<(String, String, R, usize)>,
}

const CYCLE: [f64; 3] = [0.5, 2.0 / 3.0, 1.0 / 3.0];

/// Works out the new frame. `screens` are visible frames (menu bar and Dock removed), top-left origin.
pub fn compute(cmd: &WinCmd, app: &str, win: R, screens: &[R], s: &Settings, st: &mut State) -> Option<R> {
    let idx = screens
        .iter()
        .position(|r| r.contains(win.center()))
        .unwrap_or(0);
    let screen = *screens.get(idx)?;
    let area = screen.inset(s.outer_gap);
    let mut out = match cmd.kind {
        Kind::Layout(a, w, h, xo, yo) => {
            let (mut wf, mut hf) = (frac(w), frac(h));
            let halves = ["leftHalf", "rightHalf", "topHalf", "bottomHalf"];
            if s.cycle_sizes && halves.contains(&cmd.key) {
                let step = match &st.cycle {
                    Some((ca, ck, cr, n)) if ca == app && ck == cmd.key && cr.close(&win) => (n + 1) % 3,
                    _ => 0,
                };
                if cmd.key == "leftHalf" || cmd.key == "rightHalf" {
                    wf = CYCLE[step];
                } else {
                    hf = CYCLE[step];
                }
                let r = place(area, a, wf, hf, xo / 100.0, yo / 100.0, s.inner_gap);
                st.cycle = Some((app.to_string(), cmd.key.to_string(), r, step));
                r
            } else {
                place(area, a, wf, hf, xo / 100.0, yo / 100.0, s.inner_gap)
            }
        }
        Kind::Maximize => area,
        Kind::AlmostMaximize => place(area, Anchor::C, s.almost, s.almost, 0.0, 0.0, 0.0),
        Kind::ReasonableSize => {
            let w = (screen.w * REASONABLE.0).min(REASONABLE.1);
            let h = (screen.h * REASONABLE.0).min(REASONABLE.2);
            R::new(screen.x + (screen.w - w) / 2.0, screen.y + (screen.h - h) / 2.0, w, h)
        }
        Kind::Center => R::new(area.x + (area.w - win.w) / 2.0, area.y + (area.h - win.h) / 2.0, win.w, win.h),
        Kind::MaxHeight => R::new(win.x, area.y, win.w, area.h),
        Kind::MaxWidth => R::new(area.x, win.y, area.w, win.h),
        Kind::Smaller => {
            let w = (win.w - 2.0 * s.step).max(screen.w * SMALLEST);
            let h = (win.h - 2.0 * s.step).max(screen.h * SMALLEST);
            R::new(win.x + (win.w - w) / 2.0, win.y + (win.h - h) / 2.0, w, h)
        }
        Kind::Larger => {
            let x = (win.x - s.step).max(area.x);
            let y = (win.y - s.step).max(area.y);
            let r = (win.x + win.w + s.step).min(area.x + area.w);
            let b = (win.y + win.h + s.step).min(area.y + area.h);
            R::new(x, y, r - x, b - y)
        }
        Kind::Move(d) => match d {
            Dir::Left => R::new(area.x, win.y, win.w, win.h),
            Dir::Right => R::new(area.x + area.w - win.w, win.y, win.w, win.h),
            Dir::Up => R::new(win.x, area.y, win.w, win.h),
            Dir::Down => R::new(win.x, area.y + area.h - win.h, win.w, win.h),
        },
        Kind::Nudge(d) => match d {
            Dir::Left => R::new(win.x - s.step, win.y, win.w, win.h),
            Dir::Right => R::new(win.x + s.step, win.y, win.w, win.h),
            Dir::Up => R::new(win.x, win.y - s.step, win.w, win.h),
            Dir::Down => R::new(win.x, win.y + s.step, win.w, win.h),
        },
        Kind::Display(delta) => {
            if screens.len() < 2 {
                return None;
            }
            let n = screens.len() as i32;
            let to = screens[((idx as i32 + delta).rem_euclid(n)) as usize];
            let rx = (win.x - screen.x) / screen.w;
            let ry = (win.y - screen.y) / screen.h;
            let w = win.w.min(to.w);
            let h = win.h.min(to.h);
            R::new(to.x + rx * to.w, to.y + ry * to.h, w, h)
        }
        Kind::Restore => {
            let prev = st.previous.remove(app)?;
            return Some(prev);
        }
    };
    out.w = out.w.round();
    out.h = out.h.round();
    out.x = out.x.round();
    out.y = out.y.round();
    st.previous.insert(app.to_string(), win);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halves_and_cycle() {
        let cmds = commands();
        let left = cmds.iter().find(|c| c.key == "leftHalf").unwrap();
        let screen = R::new(0.0, 25.0, 1200.0, 800.0);
        let mut st = State::default();
        let a = compute(left, "A", R::new(100.0, 100.0, 400.0, 300.0), &[screen], &SETTINGS, &mut st).unwrap();
        assert_eq!(a, R::new(0.0, 25.0, 600.0, 800.0));
        let b = compute(left, "A", a, &[screen], &SETTINGS, &mut st).unwrap();
        assert_eq!(b.w, 800.0);
        let c = compute(left, "A", b, &[screen], &SETTINGS, &mut st).unwrap();
        assert_eq!(c.w, 400.0);
    }

    #[test]
    fn reasonable_size_caps() {
        let cmds = commands();
        let cmd = cmds.iter().find(|c| c.key == "reasonableSize").unwrap();
        let screen = R::new(0.0, 0.0, 2560.0, 1440.0);
        let r = compute(cmd, "A", R::new(0.0, 0.0, 100.0, 100.0), &[screen], &SETTINGS, &mut State::default()).unwrap();
        assert_eq!((r.w, r.h), (1024.0, 864.0));
    }
}

// ---------- macOS side ----------

use std::process::Command;

fn self_name() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "wispbar".into())
}

pub fn run_jxa(script: &str) -> Result<String, String> {
    let out = Command::new("osascript")
        .args(["-l", "JavaScript", "-e", script])
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

const PERMISSION_HINT: &str =
    "Allow Wispbar in System Settings › Privacy & Security › Accessibility";

/// Hides this app, finds the window that is now in front, and returns (app, frame, screens).
fn front_window() -> Result<(String, R, Vec<R>), String> {
    let script = format!(
        r#"ObjC.import('AppKit');
var se = Application('System Events');
var me = '{me}';
try {{ se.processes.byName(me).visible = false; }} catch (e) {{}}
delay(0.25);
try {{
  var p = se.processes.whose({{frontmost: true}})[0];
  var w = p.windows[0];
  var pos = w.position(); var size = w.size();
  var screens = $.NSScreen.screens; var n = screens.count;
  var primaryH = screens.objectAtIndex(0).frame.size.height;
  var out = [];
  for (var i = 0; i < n; i++) {{
    var v = screens.objectAtIndex(i).visibleFrame;
    out.push([v.origin.x, primaryH - (v.origin.y + v.size.height), v.size.width, v.size.height]);
  }}
  JSON.stringify({{app: p.name(), x: pos[0], y: pos[1], w: size[0], h: size[1], screens: out}});
}} catch (e) {{
  try {{ se.processes.byName(me).visible = true; }} catch (e2) {{}}
  throw e;
}}"#,
        me = self_name()
    );
    let s = run_jxa(&script)?;
    let v: serde_json::Value = serde_json::from_str(&s).map_err(|e| e.to_string())?;
    let f = |k: &str| v[k].as_f64().unwrap_or(0.0);
    let screens = v["screens"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|s| {
                    let s = s.as_array()?;
                    Some(R::new(s[0].as_f64()?, s[1].as_f64()?, s[2].as_f64()?, s[3].as_f64()?))
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    Ok((v["app"].as_str().unwrap_or("").to_string(), R::new(f("x"), f("y"), f("w"), f("h")), screens))
}

fn set_frame(app: &str, r: R) -> Result<(), String> {
    let script = format!(
        r#"var se = Application('System Events');
var w = se.processes.byName({app:?}).windows[0];
w.position = [{x}, {y}]; w.size = [{w}, {h}]; w.position = [{x}, {y}];"#,
        app = app,
        x = r.x as i64,
        y = r.y as i64,
        w = r.w as i64,
        h = r.h as i64
    );
    run_jxa(&script).map(|_| ())
}

/// Runs one command against the frontmost window of another app. Blocking; call it off the UI thread.
pub fn execute(cmd: &WinCmd, st: &mut State) -> Result<String, String> {
    let (app, win, screens) = front_window().map_err(|e| {
        if e.contains("-1719") || e.contains("-25211") || e.contains("assistive") || e.contains("not allowed") {
            PERMISSION_HINT.to_string()
        } else {
            e
        }
    })?;
    let target = compute(cmd, &app, win, &screens, &live(), st).ok_or_else(|| "Nothing to do".to_string())?;
    set_frame(&app, target)?;
    Ok(format!("{} — {}", cmd.title, app))
}

/// Hides this app and pastes the clipboard into the app behind it.
pub fn paste_into_front_app() -> Result<(), String> {
    let script = format!(
        r#"var se = Application('System Events');
var me = '{me}';
try {{ se.processes.byName(me).visible = false; }} catch (e) {{}}
delay(0.2);
try {{ se.keystroke('v', {{using: 'command down'}}); }} catch (e) {{
  try {{ se.processes.byName(me).visible = true; }} catch (e2) {{}}
  throw e;
}}"#,
        me = self_name()
    );
    run_jxa(&script).map(|_| ()).map_err(|_| PERMISSION_HINT.to_string())
}
