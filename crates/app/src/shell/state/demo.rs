//! The values the design system gallery's demo controls hold.

use nsh_core::prelude::*;

use super::AppState;

impl AppState {
    /// How many demo presses the gallery counted.
    pub fn presses(&self) -> u32 {
        self.presses.get()
    }

    /// Counts one demo press.
    pub fn record_press(&self) {
        self.presses.update(|presses| *presses += 1);
    }

    /// The gallery's text field.
    pub fn demo_text(&self) -> String {
        self.demo_text.get()
    }

    /// Replaces the gallery's text field content.
    pub fn set_demo_text(&self, text: &str) {
        self.demo_text.set(text.to_owned());
    }

    /// The gallery's switch.
    pub fn demo_switch(&self) -> bool {
        self.demo_switch.get()
    }

    /// Turns the gallery's switch on or off.
    pub fn set_demo_switch(&self, on: bool) {
        self.demo_switch.set(on);
    }

    /// The gallery's checkbox.
    pub fn demo_checkbox(&self) -> bool {
        self.demo_checkbox.get()
    }

    /// Checks or unchecks the gallery's checkbox.
    pub fn set_demo_checkbox(&self, checked: bool) {
        self.demo_checkbox.set(checked);
    }

    /// The gallery's active tab id.
    pub fn demo_tab(&self) -> SharedString {
        self.demo_tab.get()
    }

    /// Selects a tab of the gallery.
    pub fn set_demo_tab(&self, id: &str) {
        self.demo_tab.set(SharedString::from(id.to_owned()));
    }

    /// The action the gallery's menu chose last.
    pub fn demo_menu_choice(&self) -> SharedString {
        self.demo_menu_choice.get()
    }

    /// Records what the gallery's menu chose.
    pub fn set_demo_menu_choice(&self, choice: &str) {
        self.demo_menu_choice
            .set(SharedString::from(choice.to_owned()));
    }

    /// The gallery's selected value.
    pub fn demo_select(&self) -> SharedString {
        self.demo_select.get()
    }

    /// Chooses the gallery's select value.
    pub fn set_demo_select(&self, value: &str) {
        self.demo_select.set(SharedString::from(value.to_owned()));
    }
}
