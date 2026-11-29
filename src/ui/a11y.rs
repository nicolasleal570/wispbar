//! VoiceOver: names, roles and states for the parts the screens paint by hand.
//! The search field points VoiceOver at the selected row, so moving with ↑↓ or ⌃J/⌃K reads it out.

use eframe::egui::{self, accesskit, Id, Response, WidgetInfo, WidgetType};
use std::cell::RefCell;

thread_local! {
    static ROW_LABEL: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Runs `f` with `label` naming the control it draws, such as the toggle at the end of a Settings row.
pub fn labelled<R>(label: &str, f: impl FnOnce() -> R) -> R {
    let old = ROW_LABEL.with(|l| l.replace(Some(label.to_string())));
    let r = f();
    ROW_LABEL.with(|l| *l.borrow_mut() = old);
    r
}

/// The name set by `labelled`, else `fallback`.
pub fn label_or(fallback: &str) -> String {
    ROW_LABEL.with(|l| l.borrow().clone()).unwrap_or_else(|| fallback.to_string())
}

fn node_id(id: Id) -> accesskit::NodeId {
    id.value().into()
}

/// A row of a list the keyboard moves through.
pub fn option(resp: &Response, label: &str, selected: bool) {
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::SelectableLabel, true, label));
    resp.ctx.accesskit_node_builder(resp.id, |n| {
        n.set_role(accesskit::Role::ListBoxOption);
        n.clear_toggled();
        if selected {
            n.set_selected(true);
        }
    });
}

/// A search or filter field: its name, and the row VoiceOver should read as the one in focus.
pub fn search(ctx: &egui::Context, field: Id, label: &str, active: Option<Id>) {
    ctx.accesskit_node_builder(field, |n| {
        n.set_label(label);
        if let Some(a) = active {
            n.set_active_descendant(node_id(a));
        }
    });
}

pub fn button(resp: &Response, label: &str) {
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, resp.enabled(), label));
}

/// A tab or choice that is on or off, read as "selected".
pub fn tab(resp: &Response, label: &str, selected: bool) {
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
    resp.ctx.accesskit_node_builder(resp.id, |n| {
        n.set_role(accesskit::Role::Tab);
        if selected {
            n.set_selected(true);
        }
    });
}

pub fn switch(resp: &Response, label: &str, on: bool) {
    resp.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, on, label));
    resp.ctx.accesskit_node_builder(resp.id, |n| n.set_role(accesskit::Role::Switch));
}

/// A choice among a few options ("1 week"), read with the option that is picked.
pub fn choice(resp: &Response, label: &str, value: &str) {
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::ComboBox, true, label));
    resp.ctx.accesskit_node_builder(resp.id, |n| n.set_value(value));
}
