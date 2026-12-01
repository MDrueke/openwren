//! Keyboard shortcuts while a message has the keyboard.
//!
//! Mail is shown in a frame that runs no scripts. Once a click puts the keyboard there,
//! key presses go to the frame and never reach the window's shortcut listener, and in
//! WebKit no listener can be added to the frame from outside either. GTK sees every key
//! before WebKit does, so the window reports shortcut keys to the interface here, which
//! acts on them only while the message frame has the keyboard. The key still goes on to
//! WebKit as usual, so copying a selection with Ctrl+C keeps working.

use serde::Serialize;

#[derive(Clone, Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FrameKey {
    /// As a browser names it in `KeyboardEvent.key`: "n", "R", "Delete", "F9".
    pub key: String,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
}

/// Keys the shortcuts use without a modifier; plain typing is never passed on.
const PLAIN: [&str; 5] = ["Delete", "Insert", "Backspace", "F5", "F9"];

/// The key as the interface would see it, if it can be a shortcut.
pub fn shortcut(key: String, ctrl: bool, shift: bool, alt: bool, meta: bool) -> Option<FrameKey> {
    (ctrl || alt || meta || PLAIN.contains(&key.as_str())).then_some(FrameKey { key, ctrl, shift, alt, meta })
}

/// GDK's key name for keys without a character, in the browser's spelling.
fn named(name: &str) -> String {
    match name {
        "BackSpace" => "Backspace".into(),
        "Return" | "KP_Enter" => "Enter".into(),
        "KP_Delete" => "Delete".into(),
        "KP_Insert" => "Insert".into(),
        other => other.into(),
    }
}

#[cfg(target_os = "linux")]
pub fn watch(app: &tauri::AppHandle) {
    use gtk::prelude::*;
    use tauri::{Emitter, Manager};
    let Some(window) = app.get_webview_window("main") else { return };
    let Ok(gtk_window) = window.gtk_window() else { return };
    let app = app.clone();
    gtk_window.connect_key_press_event(move |_, event| {
        let state = event.state();
        let keyval = event.keyval();
        let key = match keyval.to_unicode().filter(|c| !c.is_control()) {
            Some(c) => c.to_string(),
            None => keyval.name().map(|n| named(&n)).unwrap_or_default(),
        };
        let found = shortcut(
            key,
            state.contains(gtk::gdk::ModifierType::CONTROL_MASK),
            state.contains(gtk::gdk::ModifierType::SHIFT_MASK),
            state.contains(gtk::gdk::ModifierType::MOD1_MASK),
            state.intersects(gtk::gdk::ModifierType::SUPER_MASK | gtk::gdk::ModifierType::META_MASK),
        );
        if let Some(found) = found {
            // This handler runs before WebKit passes the key on to the page. Report it only
            // once WebKit has done so, so the page never acts on a key the frame has not had yet.
            let app = app.clone();
            gtk::glib::idle_add_local_once(move || {
                let _ = app.emit("frame-key", found);
            });
        }
        // Never swallow the key: WebKit handles it as before.
        gtk::glib::Propagation::Proceed
    });
}

#[cfg(not(target_os = "linux"))]
pub fn watch(_app: &tauri::AppHandle) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_typing_is_not_passed_on() {
        assert_eq!(shortcut("n".into(), false, false, false, false), None);
        assert_eq!(shortcut("N".into(), false, true, false, false), None);
        assert_eq!(shortcut("Enter".into(), false, false, false, false), None);
    }

    #[test]
    fn shortcuts_are_passed_on() {
        assert_eq!(shortcut("n".into(), true, false, false, false).map(|k| k.key), Some("n".into()));
        assert!(shortcut("R".into(), true, true, false, false).is_some_and(|k| k.shift));
        for key in PLAIN {
            assert!(shortcut(key.into(), false, false, false, false).is_some(), "{key}");
        }
    }

    #[test]
    fn gdk_names_follow_the_browser() {
        assert_eq!(named("BackSpace"), "Backspace");
        assert_eq!(named("KP_Delete"), "Delete");
        assert_eq!(named("F9"), "F9");
    }
}
