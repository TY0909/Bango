//! Navigation stack and page wrappers over `nsh_base`.

use nsh_base::{nav_page as base_nav_page, nav_stack as base_nav_stack};
use nsh_core::ScreenAnimation;
use nsh_core::prelude::*;

/// The app's navigation stack: `home` at the base and `pushed` pages stacked on top.
pub fn nav_stack(home: impl IntoElement, pushed: impl IntoElement) -> impl IntoElement {
    base_nav_stack().flex_1().w_full().child(home).child(pushed)
}

/// One page in [`nav_stack`], always hiding the system header in favor of the
/// app's own top bar / secondary header.
pub struct NavPage {
    key: SharedString,
    title: SharedString,
    content: AnyElement,
    animated: bool,
    on_dismiss: Option<Box<dyn Fn()>>,
}

/// Builds a [`NavPage`] with key, accessible title, and body content.
pub fn nav_page(
    key: impl Into<SharedString>,
    title: impl Into<SharedString>,
    content: impl IntoElement,
) -> NavPage {
    NavPage {
        key: key.into(),
        title: title.into(),
        content: content.into_element(),
        animated: true,
        on_dismiss: None,
    }
}

impl NavPage {
    /// Controls whether pushing/popping uses the default stack transition.
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }

    /// Called when the platform dismisses this page.
    pub fn on_dismiss(mut self, on_dismiss: impl Fn() + 'static) -> Self {
        self.on_dismiss = Some(Box::new(on_dismiss));
        self
    }
}

impl IntoElement for NavPage {
    fn into_element(self) -> AnyElement {
        let mut page = base_nav_page()
            .key(self.key)
            .title(self.title)
            .header_visible(false)
            .child(self.content);
        if !self.animated {
            page = page.animation(ScreenAnimation::None);
        }
        if let Some(on_dismiss) = self.on_dismiss {
            page = page.on_dismiss(on_dismiss);
        }
        page.into_element()
    }
}
