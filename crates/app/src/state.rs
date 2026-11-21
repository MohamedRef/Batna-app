//! App-wide reactive state and shared update paths.

use crate::{Screen, prefs};
use dioxus::prelude::*;

/// App-wide UI state, shared through context.
#[derive(Clone, Copy)]
pub struct Ui {
    pub screen: Signal<Screen>,
    /// This device's theme and text size (Settings › Look).
    pub prefs: Signal<prefs::DevicePrefs>,
    /// A focused study task is open: the phone bar hides
    /// (`parts::use_focus_mode`).
    pub focus: Signal<bool>,
}

impl Ui {
    /// A screen's own entry (sidebar, More, the Go menu, quick search).
    /// Cases shares its screen with the calculators, so its own entry
    /// leaves the Calculators tab a visit to الحاسبات left on show.
    pub fn go(mut self, screen: Screen) {
        if screen == Screen::Cases {
            crate::case::leave_calculators();
        }
        self.screen.set(screen);
    }

    /// One update-and-save path for every device preference control.
    pub fn update_prefs(mut self, update: impl FnOnce(&mut prefs::DevicePrefs)) {
        let mut next = *self.prefs.peek();
        update(&mut next);
        self.prefs.set(next);
        next.save();
    }
}
