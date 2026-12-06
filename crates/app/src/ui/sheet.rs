//! Sheet: a panel at the window's edge, over a scrim.

use std::rc::Rc;

use nsh_base::theme;
use nsh_core::element::FontWeight;
use nsh_core::geometry::px;
use nsh_core::overlay::Placement;
use nsh_core::prelude::*;

use crate::ui::{dialog::close_button, tokens};

/// A sheet from the right edge, with a title, content and a footer.
pub struct Sheet {
    open: Option<Box<dyn Fn() -> bool>>,
    title: SharedString,
    description: Option<SharedString>,
    content: Vec<AnyElement>,
    footer: Vec<AnyElement>,
    on_close: Option<Rc<dyn Fn()>>,
    on_closed: Option<Rc<dyn Fn()>>,
}

/// A sheet titled `title`. Put it in the tree to show it; leave it out to
/// close it.
pub fn sheet(title: impl Into<SharedString>) -> Sheet {
    Sheet {
        open: None,
        title: title.into(),
        description: None,
        content: Vec::new(),
        footer: Vec::new(),
        on_close: None,
        on_closed: None,
    }
}

impl Sheet {
    /// Shows the sheet while `open` reads true. A sheet the caller shows and
    /// hides this way animates in and out; one only put in the tree for its
    /// open state would vanish at once when it closes.
    pub fn open(mut self, open: impl Fn() -> bool + 'static) -> Self {
        self.open = Some(Box::new(open));
        self
    }

    /// Explains the panel under its title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Adds scrollable content below the header.
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.content.push(content.into_element());
        self
    }

    /// Adds actions pinned to the bottom.
    pub fn footer(mut self, action: impl IntoElement) -> Self {
        self.footer.push(action.into_element());
        self
    }

    /// Runs when the user closes it (Escape, the backdrop, the close
    /// button). The owner drops it from the tree.
    pub fn on_close(mut self, on_close: impl Fn() + 'static) -> Self {
        self.on_close = Some(Rc::new(on_close));
        self
    }

    /// Runs once the exit animation has finished. The owner can then take the
    /// sheet out of the tree, leaving nothing behind to be drawn again.
    pub fn on_closed(mut self, on_closed: impl Fn() + 'static) -> Self {
        self.on_closed = Some(Rc::new(on_closed));
        self
    }
}

impl IntoElement for Sheet {
    fn into_element(self) -> AnyElement {
        let title = self.title.clone();
        let on_close = self.on_close;
        let on_closed = self.on_closed;
        let press_close = on_close.clone();
        let close = on_close.as_ref().map(|_| {
            move || {
                if let Some(on_close) = &press_close {
                    on_close();
                }
            }
        });
        let mut header = view()
            .w_full()
            .flex_row()
            .items_center()
            .gap_3()
            .px_4()
            .py_3()
            .child(
                view()
                    .flex_col()
                    .flex_1()
                    .gap_1()
                    .child(
                        text(title.clone())
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .children(self.description.map(|description| {
                        text(description)
                            .text_xs()
                            .text_color(move || theme().muted_foreground)
                    })),
            );
        if let Some(close) = close {
            header = header.child(close_button(close));
        }
        let mut body = view().flex_col().flex_1().gap_3().px_4().overflow_hidden();
        for content in self.content {
            body = body.child(content);
        }
        let mut footer = view().flex_col().w_full();
        if !self.footer.is_empty() {
            footer = footer
                .flex_row()
                .justify_end()
                .gap_2()
                .px_4()
                .py_3()
                .children(self.footer);
        }
        let sheet = nsh_base::sheet().side(Placement::Right);
        let sheet = match self.open {
            Some(open) => sheet.open(open),
            None => sheet.open(true),
        };
        sheet
            .popup_style(|style| {
                // A surface of its own, not the page's colour: the panel
                // slides over the scrim, so its leading edge stays visible
                // even in the light appearance.
                style
                    .w(px(tokens::sheet_width()))
                    .flex_col()
                    .bg(move || theme().card)
                    .border_l_1()
                    .border_color(move || theme().border)
                    .shadow_lg()
            })
            .backdrop_style(|style| style.bg(tokens::scrim))
            .accessibility_label(Some(self.title))
            .on_close(move || {
                if let Some(on_closed) = &on_closed {
                    on_closed();
                }
            })
            .on_cancel(move || {
                if let Some(on_close) = &on_close {
                    on_close();
                }
            })
            .child(header)
            .child(body)
            .child(footer)
            .into_element()
    }
}
