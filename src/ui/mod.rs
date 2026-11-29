//! Interface layer: Ledger theme tokens, vector glyphs and the components screens are built from.

// Components not yet used by a screen are kept for phases 3–6.
#[allow(dead_code)]
pub mod a11y;
pub mod components;
pub mod gallery;
pub mod glyph;
pub mod glyphs;
pub mod kbnav;
pub mod motion;
// Tokens and components are defined ahead of the screens that will use them (phases 3–6).
#[allow(dead_code)]
pub mod theme;

/// Key labels as VoiceOver should say them: "⌘↵" → "Command Return".
pub fn a11y_keys(keys: &str) -> String {
    keys.chars()
        .map(|c| match c {
            '⌘' => "Command".to_string(),
            '⌥' => "Option".into(),
            '⌃' => "Control".into(),
            '⇧' => "Shift".into(),
            '↵' => "Return".into(),
            '⇥' => "Tab".into(),
            '⌫' => "Delete".into(),
            c => c.to_string(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}
