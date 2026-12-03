//! Regression tests for the launcher's behaviour: shortcuts, search, editing, settings and onboarding.
//! The app runs headless here: a plain egui context, seeded data that is never saved, no hotkeys,
//! no pasteboard. Keys are fed in as egui events, one frame at a time.

use crate::platform::HotkeyAction;
use crate::screens::{spec_from_press, spec_label, Practice};
use crate::screens::spec_keys;
use crate::store::Data;
use crate::*;
use eframe::egui::{self, pos2, vec2, Event, Key, Modifiers, RawInput, Rect};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::channel;

// ---------- harness ----------

fn app_with(data: Data) -> App {
    let ctx = egui::Context::default();
    theme::install_fonts(&ctx);
    theme::apply_visuals(&ctx);
    let mut app = App::build(Wiring {
        ctx,
        data,
        apps: vec![],
        files: system::FileIndex::empty(),
        shot: None,
        hotkeys: None,
        signals: channel().1,
        clip_rx: None,
        clipboard: None,
        skip_private: Arc::new(AtomicBool::new(true)),
    });
    app.persist = false;
    app.data.onboarded = true;
    step(&mut app, vec![], Modifiers::NONE);
    app
}

/// Fresh first-run data: the four sample snippets, three quicklinks, one note.
fn app() -> App {
    app_with(Data::from_json(""))
}

/// Runs one frame with these events.
fn step(app: &mut App, events: Vec<Event>, modifiers: Modifiers) {
    let ctx = app.ctx.clone();
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(960.0, 640.0))),
        modifiers,
        events,
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| app.frame(ctx));
}

fn press(app: &mut App, key: Key, modifiers: Modifiers) {
    let ev = Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
    step(app, vec![ev], modifiers);
    // a quiet frame after, like a real key release
    step(app, vec![], Modifiers::NONE);
}

fn type_text(app: &mut App, text: &str) {
    step(app, vec![Event::Text(text.into())], Modifiers::NONE);
}

fn titles(sections: &[Section]) -> Vec<(String, Vec<String>)> {
    sections.iter().filter(|s| !s.items.is_empty()).map(|s| (s.title.clone(), s.items.iter().map(|i| i.title.clone()).collect())).collect()
}

fn root_with(app: &mut App, q: &str) -> Vec<(String, Vec<String>)> {
    app.query = q.into();
    let s = app.sections();
    titles(&s)
}

const CMD: Modifiers = Modifiers::COMMAND;
const CTRL: Modifiers = Modifiers::CTRL;

// ---------- shortcut strings ----------

#[test]
fn key_press_becomes_shortcut_in_macos_order() {
    assert_eq!(spec_from_press(Key::L, Modifiers::ALT | CMD).as_deref(), Some("alt+cmd+l"));
    assert_eq!(spec_from_press(Key::K, CTRL | Modifiers::SHIFT | CMD | Modifiers::ALT).as_deref(), Some("ctrl+alt+shift+cmd+k"));
    assert_eq!(spec_from_press(Key::Space, CTRL).as_deref(), Some("ctrl+space"));
    assert_eq!(spec_from_press(Key::F5, Modifiers::ALT).as_deref(), Some("alt+f5"));
    assert_eq!(spec_from_press(Key::Comma, CMD).as_deref(), Some("cmd+comma"));
}

#[test]
fn plain_and_shift_only_letters_are_never_global_shortcuts() {
    assert_eq!(spec_from_press(Key::L, Modifiers::NONE), None);
    assert_eq!(spec_from_press(Key::L, Modifiers::SHIFT), None);
    assert_eq!(spec_from_press(Key::Escape, CMD), None);
    assert_eq!(spec_from_press(Key::Backspace, CMD), None);
}

#[test]
fn recorded_shortcuts_parse_for_the_hotkey_library() {
    let presses = [
        (Key::L, Modifiers::ALT | CMD),
        (Key::Space, CMD),
        (Key::Num5, CTRL),
        (Key::F12, Modifiers::ALT),
        (Key::OpenBracket, CMD),
        (Key::Slash, CTRL | Modifiers::SHIFT),
        (Key::ArrowLeft, CTRL | Modifiers::ALT),
        (Key::Backtick, CMD),
    ];
    for (k, m) in presses {
        let spec = spec_from_press(k, m).unwrap();
        assert!(spec.parse::<global_hotkey::hotkey::HotKey>().is_ok(), "{spec} doesn't parse");
    }
    for spec in store::default_hotkeys().values() {
        assert!(spec.parse::<global_hotkey::hotkey::HotKey>().is_ok(), "default {spec} doesn't parse");
    }
}

#[test]
fn shortcuts_show_as_keycaps() {
    assert_eq!(spec_keys("alt+cmd+v"), ["⌥", "⌘", "V"]);
    assert_eq!(spec_keys("ctrl+cmd+space"), ["⌃", "⌘", "space"]);
    assert_eq!(spec_label("alt+cmd+v"), "⌥⌘V");
    assert_eq!(spec_label("cmd+space"), "⌘ Space");
    assert_eq!(spec_label("ctrl+bracketleft"), "⌃[");
}

#[test]
fn action_labels_read_as_shortcuts() {
    assert_eq!(shortcut_from_label("⌘E"), Some((CMD, Key::E)));
    assert_eq!(shortcut_from_label("⌃⇧X"), Some((CTRL | Modifiers::SHIFT, Key::X)));
    assert_eq!(shortcut_from_label("⇧⌘C"), Some((Modifiers::SHIFT | CMD, Key::C)));
    assert_eq!(shortcut_from_label("⌘↵"), Some((CMD, Key::Enter)));
}

#[test]
fn every_listed_action_shortcut_can_be_pressed() {
    // each label in every action list must read as a key, or the ⌘K hints lie
    let mut a = app();
    a.data.add_clip("hello".into());
    let items: Vec<Item> = core_commands()
        .into_iter()
        .chain(a.data.snippets.iter().map(|s| Item { id: s.id.clone(), title: s.name.clone(), subtitle: String::new(), accessory: String::new(), icon: Icon::Row(ui::components::RowIcon::Neutral("text")), act: Act::Snippet(s.id.clone()) }))
        .chain(std::iter::once(Item { id: "c".into(), title: "hello".into(), subtitle: String::new(), accessory: String::new(), icon: Icon::Row(ui::components::RowIcon::Neutral("text")), act: Act::Clip(0) }))
        .collect();
    for it in items {
        for (label, keys, _) in a.actions_for(&it) {
            assert!(shortcut_from_label(keys).is_some(), "{label}: “{keys}” isn't a key");
        }
    }
}

#[test]
fn copy_shortcuts_survive_egui_turning_them_into_clipboard_events() {
    let ctx = egui::Context::default();
    let mut hit = false;
    let input = RawInput { modifiers: Modifiers::SHIFT | CMD, events: vec![Event::Copy], ..Default::default() };
    let _ = ctx.run(input, |ctx| hit = consume_shortcut(ctx, Modifiers::SHIFT | CMD, Key::C));
    assert!(hit, "⇧⌘C arrives as Event::Copy and must still count");
    let mut wrong = true;
    let input = RawInput { modifiers: CMD, events: vec![Event::Cut], ..Default::default() };
    let _ = ctx.run(input, |ctx| wrong = consume_shortcut(ctx, Modifiers::SHIFT | CMD, Key::C));
    assert!(!wrong);
}

// ---------- action shortcuts ----------

#[test]
fn cmd_e_edits_the_selected_snippet() {
    let mut a = app();
    a.go(View::Snippets);
    step(&mut a, vec![], Modifiers::NONE);
    let first = a.data.snippets[0].clone();
    press(&mut a, Key::E, CMD);
    assert_eq!(a.view, View::CreateSnippet);
    assert_eq!(a.form.editing.as_deref(), Some(first.id.as_str()));
    assert_eq!(a.form.name, first.name);
    assert_eq!(a.form.keyword, first.keyword);
}

#[test]
fn shortcuts_work_inside_the_actions_list() {
    let mut a = app();
    a.go(View::Quicklinks);
    step(&mut a, vec![], Modifiers::NONE);
    press(&mut a, Key::K, CMD);
    assert!(a.actions_open);
    press(&mut a, Key::E, CMD);
    assert!(!a.actions_open, "running an action closes the list");
    assert_eq!(a.view, View::CreateQuicklink);
    assert!(a.form.editing.is_some());
}

#[test]
fn ctrl_x_deletes_one_entry_and_ctrl_shift_x_all() {
    let mut a = app();
    for t in ["one", "two", "three"] {
        a.data.add_clip(t.into());
    }
    a.go(View::Clipboard);
    step(&mut a, vec![], Modifiers::NONE);
    press(&mut a, Key::X, CTRL);
    assert_eq!(a.data.clipboard.len(), 2, "⌃X removes only the selected entry");
    press(&mut a, Key::X, CTRL | Modifiers::SHIFT);
    assert!(a.data.clipboard.is_empty(), "⌃⇧X clears everything");
}

// ---------- editing ----------

#[test]
fn editing_a_snippet_changes_it_in_place() {
    let mut a = app();
    let count = a.data.snippets.len();
    a.go(View::Snippets);
    step(&mut a, vec![], Modifiers::NONE);
    let id = a.data.snippets[0].id.clone();
    press(&mut a, Key::E, CMD);
    a.form.name = "Goodbye".into();
    press(&mut a, Key::Enter, CMD);
    assert_eq!(a.view, View::Snippets, "saving returns to the list");
    assert_eq!(a.data.snippets.len(), count, "no new snippet");
    let s = a.data.snippets.iter().find(|s| s.id == id).unwrap();
    assert_eq!(s.name, "Goodbye");
    assert_eq!(s.keyword, "!bye", "its own keyword isn't a conflict");
}

#[test]
fn an_empty_note_is_not_kept_when_the_editor_is_left_another_way() {
    let mut a = app();
    let before = a.data.notes.len();
    a.create_note();
    assert_eq!(a.data.notes.len(), before + 1, "the note exists while it is being written");
    // The reset path (⌘Space, the 90-second reset), not Esc.
    a.reset_to_root();
    assert_eq!(a.data.notes.len(), before, "an empty note is dropped");

    a.create_note();
    if let View::NoteEdit(id) = &a.view {
        let id = id.clone();
        if let Some(n) = a.data.notes.iter_mut().find(|n| n.id == id) {
            n.body = "kept".into();
        }
    }
    a.reset_to_root();
    assert_eq!(a.data.notes.len(), before + 1, "a note with text is kept");
}

#[test]
fn a_new_snippet_cant_take_a_used_keyword() {
    let mut a = app();
    a.go(View::CreateSnippet);
    a.form.name = "Bye again".into();
    a.form.text = "ciao".into();
    a.form.keyword = "!bye".into();
    press(&mut a, Key::Enter, CMD);
    assert_eq!(a.view, View::CreateSnippet);
    assert_eq!(a.form.error_field, 2);
    assert!(a.form.error.contains("Sign-off"));
}

#[test]
fn editing_a_quicklink_changes_it_in_place() {
    let mut a = app();
    let count = a.data.quicklinks.len();
    a.go(View::Quicklinks);
    step(&mut a, vec![], Modifiers::NONE);
    let id = a.data.quicklinks[0].id.clone();
    press(&mut a, Key::E, CMD);
    a.form.text = "https://example.com/?q={argument}".into();
    press(&mut a, Key::Enter, CMD);
    assert_eq!(a.data.quicklinks.len(), count);
    assert_eq!(a.data.quicklinks.iter().find(|l| l.id == id).unwrap().link, "https://example.com/?q={argument}");
}

#[test]
fn creating_after_editing_starts_blank() {
    let mut a = app();
    a.go(View::Snippets);
    step(&mut a, vec![], Modifiers::NONE);
    press(&mut a, Key::E, CMD);
    press(&mut a, Key::Escape, Modifiers::NONE);
    a.go(View::CreateSnippet);
    assert!(a.form.editing.is_none());
    assert!(a.form.name.is_empty());
}

// ---------- search ----------

#[test]
fn bang_lists_every_snippet_first() {
    let mut a = app();
    let r = root_with(&mut a, "!");
    assert_eq!(r[0].0, "Snippets");
    assert_eq!(r[0].1.len(), 4);
}

#[test]
fn a_keyword_puts_its_snippet_on_top() {
    let mut a = app();
    assert_eq!(root_with(&mut a, "!id")[0], ("Snippets".to_string(), vec!["New ID".to_string()]));
    assert_eq!(root_with(&mut a, "!m")[0].1, ["Meeting Notes"]);
    assert_eq!(root_with(&mut a, "!BYE")[0].1, ["Sign-off"], "case doesn't matter");
}

#[test]
fn a_single_letter_doesnt_pull_in_snippets() {
    let mut a = app();
    a.data.snippets[0].keyword = "sig".into();
    assert!(root_with(&mut a, "s").iter().all(|s| s.0 != "Snippets"));
    assert_eq!(root_with(&mut a, "si")[0].1, ["Sign-off"]);
}

#[test]
fn keywords_go_quiet_when_snippets_are_off() {
    let mut a = app();
    a.data.disabled.push("cmd.snippets".into());
    assert!(root_with(&mut a, "!id").iter().all(|s| s.0 != "Snippets"));
}

#[test]
fn switched_off_modules_leave_the_line() {
    let mut a = app();
    a.data.disabled.push("cmd.notes".into());
    let ids: Vec<String> = a.commands().into_iter().map(|c| c.id).collect();
    assert!(!ids.contains(&"cmd.notes".to_string()));
    assert!(!ids.contains(&"cmd.note.create".to_string()), "its create command goes too");
    assert!(ids.contains(&"cmd.snippets".to_string()));
}

#[test]
fn aliases_can_be_changed_or_removed() {
    let mut a = app();
    assert_eq!(a.alias_for("cmd.clipboard").as_deref(), Some("cb"));
    a.data.aliases.insert("cmd.clipboard".into(), " Clip ".into());
    assert_eq!(a.alias_for("cmd.clipboard").as_deref(), Some("clip"));
    a.data.aliases.insert("cmd.clipboard".into(), "".into());
    assert_eq!(a.alias_for("cmd.clipboard"), None);
}

#[test]
fn a_custom_alias_scopes_with_tab() {
    let mut a = app();
    a.data.aliases.insert("cmd.notes".into(), "nn2".into());
    type_text(&mut a, "nn2");
    press(&mut a, Key::Tab, Modifiers::NONE);
    assert_eq!(a.view, View::Notes);
}

// ---------- list navigation ----------

#[test]
fn ctrl_j_and_ctrl_k_move_through_the_list() {
    let mut a = app();
    assert_eq!(a.sel, 0);
    press(&mut a, Key::J, CTRL);
    assert_eq!(a.sel, 1);
    press(&mut a, Key::N, CTRL);
    assert_eq!(a.sel, 2);
    press(&mut a, Key::K, CTRL);
    press(&mut a, Key::P, CTRL);
    assert_eq!(a.sel, 0);
    press(&mut a, Key::K, CTRL);
    assert_eq!(a.sel, 0, "stops at the top");
    assert!(!a.actions_open, "⌃K is not ⌘K");
}

#[test]
fn ctrl_j_moves_in_the_actions_list() {
    let mut a = app();
    a.go(View::Snippets);
    step(&mut a, vec![], Modifiers::NONE);
    press(&mut a, Key::K, CMD);
    assert!(a.actions_open);
    press(&mut a, Key::J, CTRL);
    assert_eq!(a.action_sel, 1);
    press(&mut a, Key::K, CTRL);
    assert_eq!(a.action_sel, 0);
}

#[test]
fn ctrl_h_and_ctrl_l_move_sideways_in_the_emoji_grid() {
    let mut a = app();
    a.go(View::Emoji);
    step(&mut a, vec![], Modifiers::NONE);
    press(&mut a, Key::L, CTRL);
    assert_eq!(a.sel, 1);
    press(&mut a, Key::J, CTRL);
    assert_eq!(a.sel, 1 + screens::EMOJI_COLS);
    press(&mut a, Key::H, CTRL);
    assert_eq!(a.sel, screens::EMOJI_COLS);
}

// ---------- preferences and shortcuts ----------

#[test]
fn return_key_preference_swaps_paste_and_copy() {
    let mut a = app();
    a.data.add_clip("x".into());
    let it = Item { id: "c".into(), title: "x".into(), subtitle: String::new(), accessory: String::new(), icon: Icon::Row(ui::components::RowIcon::Neutral("text")), act: Act::Clip(0) };
    assert_eq!(a.actions_for(&it)[0].0, "Paste to Active App");
    a.data.prefs.paste_on_return = false;
    assert_eq!(a.actions_for(&it)[0].0, "Copy to Clipboard");
}

#[test]
fn hotkey_bindings_follow_settings() {
    let mut a = app();
    let b = a.hotkey_bindings();
    assert!(b.contains(&("cmd+space".into(), HotkeyAction::Toggle)));
    assert!(b.contains(&("alt+cmd+v".into(), HotkeyAction::Open("clipboard"))));
    a.data.hotkeys.insert("cmd.notes".into(), "ctrl+alt+n".into());
    a.data.hotkeys.insert("window.leftHalf".into(), "ctrl+alt+left".into());
    let b = a.hotkey_bindings();
    assert!(b.contains(&("ctrl+alt+n".into(), HotkeyAction::Open("notes"))));
    let left = a.win_cmds.iter().position(|c| c.key == "leftHalf").unwrap();
    assert!(b.contains(&("ctrl+alt+left".into(), HotkeyAction::Window(left))));
    a.data.disabled.push("cmd.notes".into());
    a.data.disabled.push("cmd.windows".into());
    let b = a.hotkey_bindings();
    assert!(!b.iter().any(|x| x.0 == "ctrl+alt+n"), "a module that's off loses its shortcut");
    assert!(!b.iter().any(|x| x.0 == "ctrl+alt+left"));
    assert!(b.iter().any(|x| x.1 == HotkeyAction::Toggle), "opening Wispbar always stays");
}

#[test]
fn every_module_shortcut_opens_its_module() {
    for m in ["clipboard", "emoji", "files", "notes", "snippets", "quicklinks", "windows"] {
        assert!(module_view(m).is_some(), "{m} has a shortcut but opens nothing");
    }
}

#[test]
fn old_data_files_load_with_new_defaults() {
    // what Wispbar wrote before Settings and onboarding existed
    let old = r#"{"frecency":{"cmd.clipboard":1700000000.0},"clipboard":[],"notes":[],"snippets":[],"quicklinks":[],"seeded":true,"clipboard_keep":"P1M"}"#;
    let d = Data::from_json(old);
    assert_eq!(d.clipboard_keep, "P1M");
    assert_eq!(d.hotkeys.get("toggle").map(String::as_str), Some("cmd+space"));
    assert!(d.prefs.show_hints && d.prefs.skip_private && d.prefs.paste_on_return);
    assert_eq!(d.prefs.rem_px, 16.0);
    assert!(d.disabled.is_empty() && d.aliases.is_empty());
    assert!(!d.onboarded, "existing users see setup once");
    assert!(d.snippets.is_empty(), "already seeded: samples aren't added back");
}

#[test]
fn unreadable_data_starts_fresh_with_samples() {
    let d = Data::from_json("{ not json");
    assert_eq!(d.snippets.len(), 4);
    assert!(d.seeded);
}

#[test]
fn a_new_install_gets_the_default_shortcuts() {
    // no data file at all: ⌘Space must open Wispbar, not the ⌥Space fallback
    let d = Data::from_json("");
    assert_eq!(d.hotkeys, store::default_hotkeys());
    assert_eq!(d.clipboard_keep, "P1W");
    assert!(!d.onboarded);
}

#[test]
fn prefs_survive_a_save_and_load() {
    let mut d = Data::from_json("");
    d.prefs.rem_px = 10.0;
    d.prefs.paste_on_return = false;
    d.hotkeys.insert("cmd.notes".into(), "ctrl+alt+n".into());
    d.disabled.push("cmd.emoji".into());
    d.onboarded = true;
    let back = Data::from_json(&serde_json::to_string(&d).unwrap());
    assert_eq!(back.prefs, d.prefs);
    assert_eq!(back.hotkeys, d.hotkeys);
    assert_eq!(back.disabled, d.disabled);
    assert!(back.onboarded);
}

// ---------- recording a shortcut (Settings) ----------

fn recording(id: &str) -> App {
    let mut a = app();
    a.enter_panel(Panel::Settings(4));
    step(&mut a, vec![], Modifiers::NONE);
    a.start_recording(id);
    a
}

#[test]
fn a_taken_shortcut_asks_before_moving() {
    let mut a = recording("cmd.emoji");
    press(&mut a, Key::V, Modifiers::ALT | CMD);
    assert!(a.recording.is_none());
    assert!(a.conflict.is_some(), "asks Replace or Cancel");
    assert_eq!(a.data.hotkeys.get("cmd.clipboard").map(String::as_str), Some("alt+cmd+v"), "nothing moves yet");
    press(&mut a, Key::Enter, Modifiers::NONE);
    assert!(a.conflict.is_none());
    assert_eq!(a.data.hotkeys.get("cmd.emoji").map(String::as_str), Some("alt+cmd+v"));
    assert!(!a.data.hotkeys.contains_key("cmd.clipboard"));
}

#[test]
fn cancelling_a_conflict_changes_nothing() {
    let mut a = recording("cmd.emoji");
    press(&mut a, Key::V, Modifiers::ALT | CMD);
    press(&mut a, Key::Escape, Modifiers::NONE);
    assert!(a.conflict.is_none());
    assert!(a.panel.is_some(), "esc answers the question, it doesn't close Settings");
    assert_eq!(a.data.hotkeys.get("cmd.clipboard").map(String::as_str), Some("alt+cmd+v"));
    assert_eq!(a.data.hotkeys.get("cmd.emoji").map(String::as_str), Some("ctrl+cmd+space"));
}

#[test]
fn cmd_v_is_heard_even_as_a_paste_event() {
    let mut a = recording("cmd.notes");
    step(&mut a, vec![Event::Paste(String::new())], Modifiers::ALT | CMD);
    // heard as ⌥⌘V, which Clipboard History already has
    assert_eq!(a.conflict.as_ref().map(|c| c.1.as_str()), Some("alt+cmd+v"));
}

#[test]
fn the_open_wispbar_shortcut_cant_be_taken() {
    let mut a = recording("cmd.notes");
    press(&mut a, Key::Space, CMD);
    assert!(a.recording.is_some(), "still listening for another combination");
    assert_eq!(a.data.hotkeys.get("toggle").map(String::as_str), Some("cmd+space"));
    assert!(!a.data.hotkeys.contains_key("cmd.notes"));
}

#[test]
fn a_plain_letter_is_explained_not_saved() {
    let mut a = recording("cmd.notes");
    press(&mut a, Key::L, Modifiers::NONE);
    assert!(a.recording.is_some());
    assert!(a.shortcut_note.as_deref().unwrap_or("").contains("Hold ⌘"));
    assert!(!a.data.hotkeys.contains_key("cmd.notes"));
}

#[test]
fn esc_cancels_and_backspace_clears() {
    let mut a = recording("cmd.clipboard");
    press(&mut a, Key::Escape, Modifiers::NONE);
    assert!(a.recording.is_none());
    assert!(a.panel.is_some(), "esc while recording doesn't close Settings");
    assert_eq!(a.data.hotkeys.get("cmd.clipboard").map(String::as_str), Some("alt+cmd+v"));
    a.start_recording("cmd.clipboard");
    press(&mut a, Key::Backspace, Modifiers::NONE);
    assert!(!a.data.hotkeys.contains_key("cmd.clipboard"));
}

#[test]
fn the_open_wispbar_shortcut_cant_be_cleared() {
    let mut a = recording("toggle");
    press(&mut a, Key::Backspace, Modifiers::NONE);
    assert_eq!(a.data.hotkeys.get("toggle").map(String::as_str), Some("cmd+space"));
}

// ---------- Settings window ----------

#[test]
fn settings_tabs_follow_cmd_numbers_and_brackets() {
    let mut a = app();
    press(&mut a, Key::Comma, CMD);
    assert_eq!(a.panel, Some(Panel::Settings(0)));
    press(&mut a, Key::Num3, CMD);
    assert_eq!(a.panel, Some(Panel::Settings(2)));
    press(&mut a, Key::CloseBracket, CMD);
    assert_eq!(a.panel, Some(Panel::Settings(3)));
    press(&mut a, Key::OpenBracket, CMD);
    assert_eq!(a.panel, Some(Panel::Settings(2)));
    press(&mut a, Key::Escape, Modifiers::NONE);
    assert_eq!(a.panel, None);
    assert_eq!(a.view, View::Root);
}

// ---------- onboarding ----------

fn onboarding(step_n: usize) -> App {
    let mut a = app();
    a.enter_panel(Panel::Onboarding(step_n));
    step(&mut a, vec![], Modifiers::NONE);
    a
}

#[test]
fn permissions_step_blocks_until_both_are_granted() {
    let mut a = onboarding(4);
    a.status.folders = None;
    press(&mut a, Key::Enter, Modifiers::NONE);
    press(&mut a, Key::CloseBracket, CMD);
    assert_eq!(a.panel, Some(Panel::Onboarding(4)));
    press(&mut a, Key::OpenBracket, CMD);
    assert_eq!(a.panel, Some(Panel::Onboarding(3)), "going back is always allowed");
}

#[test]
fn other_steps_continue_with_return() {
    let mut a = onboarding(1);
    press(&mut a, Key::Enter, Modifiers::NONE);
    assert_eq!(a.panel, Some(Panel::Onboarding(2)));
}

#[test]
fn practice_line_never_runs_out_of_rows() {
    let p = Practice { text: "ab".into(), ..Default::default() };
    let rows = p.rows();
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().all(|r| r.3), "nothing matches, so all three are offered under “Use … with”");
    let p = Practice { text: "notes".into(), ..Default::default() };
    let rows = p.rows();
    assert_eq!(rows[0].2, "Search Notes");
    assert!(!rows[0].3 && rows[1].3);
    assert_eq!(rows.len(), 3);
}

#[test]
fn practice_teaches_all_five_moves() {
    let mut a = onboarding(2);
    type_text(&mut a, "x");
    assert!(a.practice.done[0], "type");
    press(&mut a, Key::J, CTRL);
    assert!(a.practice.done[1], "move");
    assert_eq!(a.practice.sel, 1);
    press(&mut a, Key::Tab, Modifiers::NONE);
    assert!(a.practice.done[2], "scope");
    assert_eq!(a.practice.scope, Some(1), "scopes into the selected row, Search Notes");
    press(&mut a, Key::K, CMD);
    assert!(a.practice.done[3], "act");
    press(&mut a, Key::Escape, Modifiers::NONE);
    assert!(a.practice.done[4], "step back");
    assert!(!a.practice.actions);
    assert_eq!(a.panel, Some(Panel::Onboarding(2)), "practice keys never leave the step");
}

#[test]
fn closing_onboarding_marks_it_done() {
    let mut a = app();
    a.data.onboarded = false;
    a.enter_panel(Panel::Onboarding(5));
    a.finish_onboarding();
    assert!(a.data.onboarded);
    assert_eq!(a.panel, None);
}

#[test]
fn launcher_shortcut_leaves_settings_for_the_launcher() {
    let mut a = app();
    a.enter_panel(Panel::Settings(2));
    a.go(View::Clipboard);
    a.toggle_pressed();
    assert_eq!(a.panel, None);
    assert_eq!(a.view, View::Root);

    a.data.onboarded = false;
    a.enter_panel(Panel::Onboarding(1));
    a.toggle_pressed();
    assert_eq!(a.panel, Some(Panel::Onboarding(1)), "only the last step takes the shortcut");
    a.enter_panel(Panel::Onboarding(screens::LAST_STEP));
    a.toggle_pressed();
    assert!(a.data.onboarded);
    assert_eq!(a.panel, None);
}

// ---------- motion ----------

#[test]
fn toasts_fade_in_hold_and_fade_out() {
    use crate::ui::motion::*;
    assert_eq!(toast_alpha(0.0), 0.0);
    assert!(toast_alpha(TOAST_IN / 2.0) > 0.3 && toast_alpha(TOAST_IN / 2.0) < 1.0);
    assert_eq!(toast_alpha(1.0), 1.0);
    assert!(toast_alpha(TOAST_LIFE - TOAST_OUT / 2.0) < 1.0);
    assert_eq!(toast_alpha(TOAST_LIFE), 0.0);
}

#[test]
fn reduced_motion_keeps_fades_but_nothing_moves() {
    use crate::ui::motion::*;
    set_reduced(true);
    assert_eq!(travel(0.0, 14.0), 0.0);
    set_reduced(false);
    assert_eq!(travel(0.0, 14.0), 14.0);
    assert_eq!(travel(1.0, 14.0), 0.0);
}

// ---------- VoiceOver ----------

use eframe::egui::accesskit;

/// One frame with the accessibility tree on; returns its nodes.
fn tree(app: &mut App, events: Vec<Event>, modifiers: Modifiers) -> Vec<(accesskit::NodeId, accesskit::Node)> {
    let ctx = app.ctx.clone();
    ctx.enable_accesskit();
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(960.0, 640.0))),
        modifiers,
        events,
        ..Default::default()
    };
    let out = ctx.run(input, |ctx| app.frame(ctx));
    out.platform_output.accesskit_update.map(|u| u.nodes).unwrap_or_default()
}

fn find<'a>(nodes: &'a [(accesskit::NodeId, accesskit::Node)], id: accesskit::NodeId) -> Option<&'a accesskit::Node> {
    nodes.iter().find(|(i, _)| *i == id).map(|(_, n)| n)
}

fn focused_row_label(nodes: &[(accesskit::NodeId, accesskit::Node)]) -> Option<String> {
    let field = nodes.iter().find(|(_, n)| n.active_descendant().is_some())?;
    find(nodes, field.1.active_descendant()?).and_then(|n| n.label().map(str::to_string))
}

#[test]
fn rows_are_options_and_one_is_selected() {
    let mut a = app();
    let nodes = tree(&mut a, vec![], Modifiers::NONE);
    let options: Vec<&accesskit::Node> = nodes.iter().map(|(_, n)| n).filter(|n| n.role() == accesskit::Role::ListBoxOption).collect();
    assert!(options.len() >= 5, "every row is a list option");
    assert!(options.iter().all(|n| n.label().is_some_and(|l| !l.is_empty())), "every row has a name");
    assert_eq!(options.iter().filter(|n| n.is_selected() == Some(true)).count(), 1);
}

#[test]
fn the_search_field_points_voiceover_at_the_selected_row() {
    let mut a = app();
    let nodes = tree(&mut a, vec![], Modifiers::NONE);
    let field = nodes.iter().find(|(_, n)| n.label() == Some("Search apps, commands and files")).expect("named search field");
    assert!(field.1.active_descendant().is_some());
    let first = focused_row_label(&nodes).unwrap();
    let ev = Event::Key { key: Key::J, physical_key: None, pressed: true, repeat: false, modifiers: CTRL };
    tree(&mut a, vec![ev], CTRL);
    let nodes = tree(&mut a, vec![], Modifiers::NONE);
    let second = focused_row_label(&nodes).unwrap();
    assert_ne!(first, second, "moving the selection moves what VoiceOver reads");
}

#[test]
fn actions_read_with_their_shortcuts() {
    let mut a = app();
    a.go(View::Snippets);
    step(&mut a, vec![], Modifiers::NONE);
    press(&mut a, Key::K, CMD);
    let nodes = tree(&mut a, vec![], Modifiers::NONE);
    let labels: Vec<String> = nodes.iter().filter_map(|(_, n)| n.label().map(str::to_string)).collect();
    assert!(labels.iter().any(|l| l == "Edit Snippet, Command E"), "{labels:?}");
    assert!(nodes.iter().any(|(_, n)| n.label() == Some("Filter actions") && n.active_descendant().is_some()));
}

#[test]
fn settings_controls_carry_their_row_names() {
    let mut a = app();
    a.enter_panel(Panel::Settings(0));
    let nodes = tree(&mut a, vec![], Modifiers::NONE);
    let named = |label: &str, role: accesskit::Role| nodes.iter().any(|(_, n)| n.label() == Some(label) && n.role() == role);
    assert!(named("Open at login", accesskit::Role::Switch));
    assert!(named("General", accesskit::Role::Tab));
    let nodes = {
        a.enter_panel(Panel::Settings(1));
        tree(&mut a, vec![], Modifiers::NONE)
    };
    assert!(nodes.iter().any(|(_, n)| n.label() == Some("Clipboard History") && n.role() == accesskit::Role::Switch));
    assert!(nodes.iter().any(|(_, n)| n.label().is_some_and(|l| l.starts_with("Clipboard History shortcut: Option Command V"))));
}

// ---------- keyboard in Settings and onboarding ----------

fn down(a: &mut App, n: usize) {
    for _ in 0..n {
        press(a, Key::ArrowDown, Modifiers::NONE);
    }
}

#[test]
fn settings_rows_work_from_the_keyboard() {
    let mut a = app();
    a.enter_panel(Panel::Settings(0));
    step(&mut a, vec![], Modifiers::NONE);
    // rows: shortcut, Spotlight, Position, Menu bar, Open at login, Check updates, Version, Shortcut hints, Aliases, px, hours
    down(&mut a, 6);
    assert_eq!(a.kb_focus, Some(5));
    press(&mut a, Key::Space, Modifiers::NONE);
    assert!(!a.data.prefs.check_updates, "Space works the focused row's switch");
    down(&mut a, 2);
    assert_eq!(a.kb_focus, Some(7));
    press(&mut a, Key::Space, Modifiers::NONE);
    assert!(!a.data.prefs.show_hints);
    for _ in 0..5 {
        press(&mut a, Key::ArrowUp, Modifiers::NONE);
    }
    assert_eq!(a.kb_focus, Some(2));
    press(&mut a, Key::ArrowLeft, Modifiers::NONE);
    assert!(!a.data.prefs.upper_third, "← steps a segmented choice");
    press(&mut a, Key::J, CTRL);
    press(&mut a, Key::K, CTRL);
    assert_eq!(a.kb_focus, Some(2), "⌃J and ⌃K move too");
}

#[test]
fn module_rows_toggle_and_record_from_the_keyboard() {
    let mut a = app();
    a.enter_panel(Panel::Settings(1));
    step(&mut a, vec![], Modifiers::NONE);
    down(&mut a, 2);
    press(&mut a, Key::Space, Modifiers::NONE);
    assert!(a.data.disabled.contains(&"cmd.snippets".to_string()));
    press(&mut a, Key::R, CMD);
    assert_eq!(a.recording.as_deref(), Some("cmd.snippets"));
}

#[test]
fn a_new_tab_starts_without_keyboard_focus() {
    let mut a = app();
    a.enter_panel(Panel::Settings(0));
    step(&mut a, vec![], Modifiers::NONE);
    down(&mut a, 3);
    press(&mut a, Key::Num2, CMD);
    assert_eq!(a.kb_focus, None);
}

// ---------- launcher details from the design review ----------

#[test]
fn footer_uses_short_action_names() {
    assert_eq!(crate::screens::footer_label("Paste to Active App"), "Paste");
    assert_eq!(crate::screens::footer_label("Open Command"), "Open");
    assert_eq!(crate::screens::footer_label("Apply Layout"), "Apply");
    assert_eq!(crate::screens::footer_label("Show in Finder"), "Show in Finder");
}

#[test]
fn times_read_like_the_design() {
    let now = store::now();
    assert_eq!(relative_time(now - 30), "Just now");
    assert_eq!(relative_time(now - 9 * 60), "9 min");
    assert_eq!(relative_time(now - 3 * 3600), "3 h");
}

#[test]
fn notes_preview_their_first_line() {
    assert_eq!(note_preview("# Launch\n\n- [x] Keycaps\n- [ ] Settings"), "Keycaps");
    assert_eq!(note_preview("Just a title"), "");
}

#[test]
fn cmd_n_makes_a_new_one() {
    let mut a = app();
    a.go(View::Snippets);
    step(&mut a, vec![], Modifiers::NONE);
    press(&mut a, Key::N, CMD);
    assert_eq!(a.view, View::CreateSnippet);
    let mut a = app();
    let notes = a.data.notes.len();
    a.go(View::Notes);
    step(&mut a, vec![], Modifiers::NONE);
    press(&mut a, Key::N, CMD);
    assert!(matches!(a.view, View::NoteEdit(_)));
    assert_eq!(a.data.notes.len(), notes + 1);
}

#[test]
fn option_digits_jump_between_emoji_categories() {
    let mut a = app();
    a.go(View::Emoji);
    step(&mut a, vec![], Modifiers::NONE);
    press(&mut a, Key::Num2, Modifiers::ALT);
    let list = a.emoji_list(&a.ctx.clone());
    assert!(a.sel > 0);
    assert_ne!(list[a.sel].2, list[0].2, "landed on the second category");
    assert_eq!(list[a.sel - 1].2, list[0].2, "at its first emoji");
    assert!(a.query.is_empty(), "⌥2 types nothing into the line");
}

#[test]
fn cmd_r_on_a_layout_records_its_shortcut() {
    let mut a = app();
    a.go(View::Windows);
    step(&mut a, vec![], Modifiers::NONE);
    press(&mut a, Key::R, CMD);
    assert_eq!(a.panel, Some(Panel::Settings(4)));
    assert!(a.recording.as_deref().is_some_and(|r| r.starts_with("window.")));
}

// ---------- menu bar ----------

#[test]
fn the_menu_shows_the_launcher_shortcut() {
    use crate::platform::{key_equivalent, KeyEquivalent};
    assert_eq!(key_equivalent("cmd+space"), KeyEquivalent { key: " ".into(), cmd: true, ..Default::default() });
    assert_eq!(key_equivalent("alt+cmd+v"), KeyEquivalent { key: "v".into(), cmd: true, alt: true, ..Default::default() });
    assert_eq!(key_equivalent("ctrl+shift+comma").key, ",");
    assert_eq!(key_equivalent("alt+left").key, "", "arrows aren't shown in the menu");
}

#[test]
fn the_menu_bar_icon_is_on_by_default_and_can_be_switched_off() {
    let mut a = app();
    assert!(a.data.prefs.menu_bar);
    a.enter_panel(Panel::Settings(0));
    step(&mut a, vec![], Modifiers::NONE);
    down(&mut a, 4);
    press(&mut a, Key::Space, Modifiers::NONE);
    assert!(!a.data.prefs.menu_bar);
}

// ---------- updates ----------

use crate::updater::{self as up, Release, UpdateState};

fn release(v: &str) -> Release {
    Release { version: v.into(), notes: String::new(), zip_url: "z".into(), sig_url: "s".into() }
}

#[test]
fn versions_compare_by_number_not_text() {
    assert!(up::is_newer("0.10.0", "0.9.0"));
    assert!(up::is_newer("v1.0.0", "0.9.9"));
    assert!(up::is_newer("1.2.1", "1.2"));
    assert!(!up::is_newer("1.2.0", "1.2.0"));
    assert!(!up::is_newer("1.1.9", "1.2.0"));
    assert!(!up::is_newer("1.3.0-beta", "1.3.0"), "a pre-release tag of the same version isn't newer");
    assert!(!up::is_newer("garbage", "1.0.0"));
    assert_eq!(up::parse_version("v2.4"), Some((2, 4, 0)));
}

#[test]
fn the_release_feed_finds_the_zip_and_its_signature() {
    let json = r#"{"tag_name":"v0.3.0","body":"  Faster files  ","assets":[
        {"name":"Wispbar-0.3.0.zip.sha256","browser_download_url":"https://x/sha"},
        {"name":"Wispbar-0.3.0.zip","browser_download_url":"https://x/zip"},
        {"name":"Wispbar-0.3.0.zip.sig","browser_download_url":"https://x/sig"}]}"#;
    let r = up::parse_release(json).unwrap();
    assert_eq!(r, Release { version: "0.3.0".into(), notes: "Faster files".into(), zip_url: "https://x/zip".into(), sig_url: "https://x/sig".into() });

    let unsigned = r#"{"tag_name":"v0.3.0","assets":[{"name":"Wispbar-0.3.0.zip","browser_download_url":"https://x/zip"}]}"#;
    assert!(up::parse_release(unsigned).unwrap_err().contains("signature"), "an unsigned release is never offered");
    assert!(up::parse_release("not json").is_err());
}

#[test]
fn only_the_release_key_can_sign_an_update() {
    let (secret, public) = up::keygen();
    let zip = b"PK fake zip bytes";
    let sig = up::sign(zip, &secret).unwrap();
    assert!(up::verify(zip, &sig, &public).is_ok());
    assert!(up::verify(b"PK tampered bytes", &sig, &public).is_err(), "a changed download fails");
    let (_, other_public) = up::keygen();
    assert!(up::verify(zip, &sig, &other_public).is_err(), "another key's signature fails");
    assert!(up::verify(zip, &sig, "").is_err(), "a build without a key installs nothing");
}

#[test]
fn updates_only_install_into_an_app_bundle() {
    use std::path::Path;
    assert_eq!(up::bundle_path(Path::new("/Applications/Wispbar.app/Contents/MacOS/wispbar")).as_deref(), Some(Path::new("/Applications/Wispbar.app")));
    assert_eq!(up::bundle_path(Path::new("/Users/me/wispbar/target/release/wispbar")), None);
}

#[test]
fn a_waiting_update_tops_the_line_and_is_searchable() {
    let mut a = app();
    assert!(!root_with(&mut a, "").iter().any(|(t, _)| t == "Wispbar"), "nothing to offer, nothing shown");
    a.update = UpdateState::Available(release("9.0.0"));
    let root = root_with(&mut a, "");
    assert_eq!(root[0], ("Wispbar".to_string(), vec!["Update Wispbar to 9.0.0".to_string()]));
    let found = root_with(&mut a, "update");
    assert!(found.iter().any(|(_, items)| items.iter().any(|i| i == "Update Wispbar to 9.0.0")));
    let it = a.update_item().unwrap();
    for (label, keys, _) in a.actions_for(&it) {
        assert!(shortcut_from_label(keys).is_some(), "{label}: “{keys}” isn't a key");
    }
}

#[test]
fn update_checks_report_only_when_asked() {
    let mut a = app();
    a.checked(Ok(None), false);
    assert_eq!(a.update, UpdateState::UpToDate);
    assert!(a.toast.is_none(), "a background check stays quiet");
    a.checked(Err("Couldn't reach GitHub".into()), true);
    assert!(matches!(a.update, UpdateState::Failed(_)));
    assert!(a.toast.as_ref().is_some_and(|t| !t.1), "Check Now says what went wrong");
    a.checked(Ok(Some(release("9.0.0"))), false);
    assert_eq!(a.update, UpdateState::Available(release("9.0.0")));
    assert!(a.data.prefs.check_updates, "on by default");
}

#[test]
fn file_search_waits_for_setup_before_reading_folders() {
    // on first launch nothing reads Desktop, Documents or Downloads until setup asks for them
    let mut a = app_with(Data::from_json(""));
    a.files_started = false;
    a.data.onboarded = false;
    a.enter_panel(Panel::Onboarding(0));
    step(&mut a, vec![], Modifiers::NONE);
    assert!(!a.files_started);
    a.finish_onboarding();
    assert!(a.files_started, "finishing setup starts file search");
}

#[test]
fn apps_include_finder_and_apps_inside_suite_folders() {
    let root = std::env::temp_dir().join(format!("wispbar-apps-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let apps = root.join("Applications");
    for d in ["Safari.app/Contents", "Adobe Photoshop 2025/Adobe Photoshop 2025.app", "Utilities/Terminal.app"] {
        std::fs::create_dir_all(apps.join(d)).unwrap();
    }
    let finder = root.join("CoreServices/Finder.app");
    std::fs::create_dir_all(&finder).unwrap();
    let found = system::apps_in(&[apps.clone(), apps.join("Utilities")], &[finder, root.join("Missing.app")]);
    let names: Vec<&str> = found.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["Adobe Photoshop 2025", "Finder", "Safari", "Terminal"]);
    let _ = std::fs::remove_dir_all(&root);
}
