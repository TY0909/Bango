//! Window-level UI chrome state: modal dialogs and the downloads drawer.

use nsh_core::prelude::*;

/// Private signals controlling top-level dialogs and the downloads drawer.
#[derive(Clone, Copy)]
pub struct Chrome {
    settings_open: Signal<bool>,
    about_open: Signal<bool>,
    sheet_open: Signal<bool>,
    sheet_present: Signal<bool>,
}

impl Chrome {
    /// Creates the chrome signals with every overlay initially closed.
    pub(super) fn new() -> Self {
        Self {
            settings_open: signal(false),
            about_open: signal(false),
            sheet_open: signal(false),
            sheet_present: signal(false),
        }
    }

    /// Whether the settings dialog is open.
    pub fn settings_open(&self) -> bool {
        self.settings_open.get()
    }

    /// Shows or hides the settings dialog.
    pub fn set_settings_open(&self, open: bool) {
        self.settings_open.set(open);
    }

    /// Toggles the settings dialog open or closed (`Cmd/Ctrl+,`).
    pub fn toggle_settings(&self) {
        self.settings_open.set(!self.settings_open.get_untracked());
    }

    /// Whether the about dialog is open.
    pub fn about_open(&self) -> bool {
        self.about_open.get()
    }

    /// Opens or closes the about dialog.
    pub fn set_about_open(&self, open: bool) {
        self.about_open.set(open);
    }

    /// Whether the downloads sheet is open.
    pub fn sheet_open(&self) -> bool {
        self.sheet_open.get()
    }

    /// Opens or closes the downloads sheet.
    ///
    /// Opening mounts it at once; closing keeps it mounted until its exit
    /// animation ends, then [`Chrome::finish_sheet_close`] takes it out of the
    /// tree so nothing of it is left behind on fullscreen/resize.
    pub fn set_sheet_open(&self, open: bool) {
        if open {
            self.sheet_present.set(true);
        }
        self.sheet_open.set(open);
    }

    /// Whether the downloads sheet is mounted (open, or playing its exit animation).
    pub fn sheet_present(&self) -> bool {
        self.sheet_present.get()
    }

    /// Unmounts the downloads sheet once its exit transition finishes, unless
    /// it was reopened in the meantime.
    pub fn finish_sheet_close(&self) {
        if !self.sheet_open.get() {
            self.sheet_present.set(false);
        }
    }
}
