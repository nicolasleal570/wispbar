//! Keyboard focus for Settings and onboarding rows: ↑↓ (or ⌃J/⌃K) move between rows, Space or ↵
//! works the row's control, ←→ step a segmented choice, ⌘R records a shortcut, A edits an alias.
//! Rows register themselves while drawing; the keys of a frame reach only the focused row.

use std::cell::Cell;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Nav {
    Activate,
    Prev,
    Next,
    Record,
    Alias,
}

thread_local! {
    static NEXT: Cell<usize> = const { Cell::new(0) };
    static FOCUS: Cell<Option<usize>> = const { Cell::new(None) };
    static ACTION: Cell<Option<Nav>> = const { Cell::new(None) };
    static IN_FOCUSED: Cell<bool> = const { Cell::new(false) };
    static MOVED: Cell<bool> = const { Cell::new(false) };
}

/// Starts a frame of rows: which one has focus, the key it gets, and whether focus just moved.
pub fn begin(focus: Option<usize>, action: Option<Nav>, moved: bool) {
    NEXT.set(0);
    FOCUS.set(focus);
    ACTION.set(action);
    MOVED.set(moved);
}

/// How many rows the frame drew.
pub fn end() -> usize {
    ACTION.set(None);
    NEXT.get()
}

/// Draws one focusable row; `f` learns whether it has focus.
pub fn row<R>(f: impl FnOnce(bool) -> R) -> R {
    let i = NEXT.get();
    NEXT.set(i + 1);
    let focused = FOCUS.get() == Some(i);
    let outer = IN_FOCUSED.replace(focused);
    let r = f(focused);
    IN_FOCUSED.set(outer);
    r
}

/// Like `row`, for rows drawn without a closure: call `leave` after the row's controls.
pub fn enter() -> bool {
    let i = NEXT.get();
    NEXT.set(i + 1);
    let focused = FOCUS.get() == Some(i);
    IN_FOCUSED.set(focused);
    focused
}

pub fn leave() {
    IN_FOCUSED.set(false);
}

/// True once, for the control inside the focused row, when its key was pressed this frame.
pub fn take(nav: Nav) -> bool {
    if IN_FOCUSED.get() && ACTION.get() == Some(nav) {
        ACTION.set(None);
        true
    } else {
        false
    }
}

/// Focus moved by key this frame: the focused row scrolls into view.
pub fn moved() -> bool {
    MOVED.get()
}
