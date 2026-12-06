//! Dialog: content over everything else, in a native modal layer.

use std::rc::Rc;

use nsh_base::theme;
use nsh_core::element::{FontWeight, ModalAnimation};
use nsh_core::geometry::px;
use nsh_core::prelude::*;

use crate::ui::{icon::IconName, icon_button, tokens};

/// A dialog anchored to the window, centered over a scrim.
pub struct Dialog {
    title: SharedString,
    description: Option<SharedString>,
    content: Vec<AnyElement>,
    footer: Vec<AnyElement>,
    on_cancel: Option<Rc<dyn Fn()>>,
}

/// A dialog titled `title`. Put it in the tree to show it; leave it out to
/// dismiss it.
pub fn dialog(title: impl Into<SharedString>) -> Dialog {
    Dialog {
        title: title.into(),
        description: None,
        content: Vec::new(),
        footer: Vec::new(),
        on_cancel: None,
    }
}

impl Dialog {
    /// Explains what the dialog asks, under the title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Adds content between the description and the footer.
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.content.push(content.into_element());
        self
    }

    /// Adds an action to the footer.
    pub fn footer(mut self, action: impl IntoElement) -> Self {
        self.footer.push(action.into_element());
        self
    }

    /// Runs when the user closes it: Escape, the backdrop, or the close
    /// button. The owner drops it from the tree.
    pub fn on_cancel(mut self, on_cancel: impl Fn() + 'static) -> Self {
        self.on_cancel = Some(Rc::new(on_cancel));
        self
    }
}

impl IntoElement for Dialog {
    fn into_element(self) -> AnyElement {
        let title = self.title.clone();
        let on_cancel = self.on_cancel;
        let close_btn_cb = on_cancel.clone();
        let backdrop_cb = on_cancel.clone();

        let mut header = view().flex_row().items_center().gap_3().child(
            text(title)
                .text_base()
                .font_weight(FontWeight::SEMIBOLD)
                .flex_1(),
        );
        if let Some(close) = close_btn_cb {
            header = header.child(close_button(move || close()));
        }

        let mut panel = view()
            .w(px(tokens::dialog_width()))
            .flex_col()
            .gap_4()
            .p_6()
            .rounded(tokens::radius_card())
            .border_1()
            .border_color(move || theme().border)
            .bg(move || theme().card)
            .text_color(move || theme().card_foreground)
            .shadow_lg()
            .child(header);
        if let Some(description) = self.description {
            panel = panel.child(
                text(description)
                    .text_sm()
                    .text_color(move || theme().muted_foreground),
            );
        }
        for content in self.content {
            panel = panel.child(content);
        }
        if !self.footer.is_empty() {
            panel = panel.child(
                view()
                    .flex_row()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .pt_2()
                    .children(self.footer),
            );
        }
        nsh_base::dialog()
            .animation(ModalAnimation::Fade)
            .close_on_escape(true)
            .close_on_backdrop_press(true)
            .on_cancel(move || {
                if let Some(on_cancel) = &on_cancel {
                    on_cancel();
                }
            })
            .label(self.title)
            .child(
                view()
                    .absolute()
                    .inset_0()
                    .bg(tokens::scrim)
                    .on_press(move |_: &PressEvent| {
                        if let Some(cb) = &backdrop_cb {
                            cb();
                        }
                    }),
            )
            .child(
                view()
                    .absolute()
                    .inset_0()
                    .items_center()
                    .justify_center()
                    .pointer_events(PointerEvents::BoxNone)
                    .child(panel),
            )
            .into_element()
    }
}

/// A small close button for a panel's header.
pub(crate) fn close_button(on_press: impl Fn() + 'static) -> impl IntoElement {
    icon_button(IconName::Close, "关闭").on_press(on_press)
}
