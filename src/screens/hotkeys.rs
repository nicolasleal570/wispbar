//! Shortcut strings ("alt+cmd+v") ↔ keycaps, and recording a new one from a key press.

use eframe::egui::{Key, Modifiers};

/// Turns a key press into a shortcut string the hotkey library understands, in macOS order
/// (⌃⌥⇧⌘). Needs at least one of ⌃ ⌥ ⌘ so plain typing never becomes a global shortcut.
pub fn spec_from_press(key: Key, m: Modifiers) -> Option<String> {
    if !(m.ctrl || m.alt || m.mac_cmd || m.command) {
        return None;
    }
    let name = key.name();
    let token = match key {
        Key::Space => "space".to_string(),
        Key::ArrowLeft => "left".into(),
        Key::ArrowRight => "right".into(),
        Key::ArrowUp => "up".into(),
        Key::ArrowDown => "down".into(),
        Key::Enter => "enter".into(),
        Key::Tab => "tab".into(),
        Key::Comma => "comma".into(),
        Key::Period => "period".into(),
        Key::Minus => "minus".into(),
        Key::Equals => "equal".into(),
        Key::Semicolon => "semicolon".into(),
        Key::Quote => "quote".into(),
        Key::Slash => "slash".into(),
        Key::Backslash => "backslash".into(),
        Key::Backtick => "backquote".into(),
        Key::OpenBracket => "bracketleft".into(),
        Key::CloseBracket => "bracketright".into(),
        Key::Escape | Key::Backspace | Key::Delete => return None,
        _ if name.chars().count() == 1 => name.to_lowercase(),
        _ if name.starts_with('F') && name[1..].chars().all(|c| c.is_ascii_digit()) => name.to_lowercase(),
        _ => return None,
    };
    let mut parts = vec![];
    if m.ctrl {
        parts.push("ctrl");
    }
    if m.alt {
        parts.push("alt");
    }
    if m.shift {
        parts.push("shift");
    }
    if m.mac_cmd || m.command {
        parts.push("cmd");
    }
    Some(format!("{}+{token}", parts.join("+")))
}

/// Keycap labels for a shortcut string: "alt+cmd+v" → ["⌥", "⌘", "V"].
pub fn spec_keys(spec: &str) -> Vec<String> {
    spec.split('+')
        .map(|t| match t {
            "cmd" | "command" | "super" | "meta" => "⌘".to_string(),
            "alt" | "option" => "⌥".into(),
            "ctrl" | "control" => "⌃".into(),
            "shift" => "⇧".into(),
            "space" => "space".into(),
            "left" => "←".into(),
            "right" => "→".into(),
            "up" => "↑".into(),
            "down" => "↓".into(),
            "enter" => "↵".into(),
            "tab" => "⇥".into(),
            "comma" => ",".into(),
            "period" => ".".into(),
            "minus" => "-".into(),
            "equal" => "=".into(),
            "semicolon" => ";".into(),
            "quote" => "'".into(),
            "slash" => "/".into(),
            "backslash" => "\\".into(),
            "backquote" => "`".into(),
            "bracketleft" => "[".into(),
            "bracketright" => "]".into(),
            other => other.to_uppercase(),
        })
        .collect()
}

/// Readable form for messages: "⌥⌘V".
pub fn spec_label(spec: &str) -> String {
    spec_keys(spec).iter().map(|k| if k == "space" { " Space".to_string() } else { k.clone() }).collect::<String>().trim().to_string()
}
