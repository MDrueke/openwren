//! Keyboard shortcuts while a message has the keyboard.
//!
//! Mail is shown in a frame that runs no scripts. Once a click puts the keyboard there,
//! key presses go to the frame and never reach the window's shortcut listener, and in
//! WebKit no listener can be added to the frame from outside either. GTK sees every key
//! before WebKit does, so the window reports shortcut keys to the interface here, which
//! acts on them only while the message frame has the keyboard (`passKeyFromFrame` in
//! HtmlBody.tsx). The key still goes on to WebKit as usual, so copying a selection with Ctrl+C
//! keeps working. Elsewhere (WebView2 on Windows) the page gets the keys from the frame itself.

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
/// The same list as `PLAIN_SHORTCUT_KEYS` in HtmlBody.tsx.
const PLAIN: [&str; 5] = ["Delete", "Insert", "Backspace", "F5", "F9"];

impl FrameKey {
    /// Whether the interface could use this key as a shortcut. Plain typing never is,
    /// so what is typed into a message is not reported.
    pub fn is_shortcut(&self) -> bool {
        self.ctrl || self.alt || self.meta || PLAIN.contains(&self.key.as_str())
    }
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
    use gtk::gdk::ModifierType;
    use gtk::prelude::*;
    use tauri::{Emitter, Manager};
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let Ok(gtk_window) = window.gtk_window() else {
        return;
    };
    let app = app.clone();
    gtk_window.connect_key_press_event(move |_, event| {
        let state = event.state();
        let keyval = event.keyval();
        let key = match keyval.to_unicode().filter(|c| !c.is_control()) {
            Some(c) => c.to_string(),
            None => keyval.name().map(|n| named(&n)).unwrap_or_default(),
        };
        let pressed = FrameKey {
            key,
            ctrl: state.contains(ModifierType::CONTROL_MASK),
            shift: state.contains(ModifierType::SHIFT_MASK),
            alt: state.contains(ModifierType::MOD1_MASK),
            meta: state.intersects(ModifierType::SUPER_MASK | ModifierType::META_MASK),
        };
        if pressed.is_shortcut() {
            // This handler runs before WebKit passes the key on to the page. Report it only
            // once WebKit has done so, so the page never acts on a key the frame has not had yet.
            let app = app.clone();
            gtk::glib::idle_add_local_once(move || {
                let _ = app.emit("frame-key", pressed);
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

    fn key(key: &str, ctrl: bool, shift: bool) -> FrameKey {
        FrameKey {
            key: key.into(),
            ctrl,
            shift,
            alt: false,
            meta: false,
        }
    }

    #[test]
    fn plain_typing_is_not_passed_on() {
        assert!(!key("n", false, false).is_shortcut());
        assert!(!key("N", false, true).is_shortcut());
        assert!(!key("Enter", false, false).is_shortcut());
    }

    #[test]
    fn shortcuts_are_passed_on() {
        assert!(key("n", true, false).is_shortcut());
        assert!(key("R", true, true).is_shortcut());
        for plain in PLAIN {
            assert!(key(plain, false, false).is_shortcut(), "{plain}");
        }
    }

    #[test]
    fn gdk_names_follow_the_browser() {
        assert_eq!(named("BackSpace"), "Backspace");
        assert_eq!(named("KP_Delete"), "Delete");
        assert_eq!(named("F9"), "F9");
    }
}
