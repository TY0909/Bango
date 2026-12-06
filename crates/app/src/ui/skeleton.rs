//! Skeleton: the shape of content that is still loading.
//!
//! A static muted block rather than a shimmer: motion draws attention to
//! the wait instead of the content, and a reduced-motion preference would
//! have to stop it anyway.

use nsh_base::theme;
use nsh_core::geometry::px;
use nsh_core::prelude::*;

use crate::ui::tokens;

/// One line of loading content, as wide as its container.
pub fn skeleton() -> impl IntoElement {
    view()
        .w_full()
        .h(px(tokens::skeleton_height()))
        .rounded(tokens::radius_skeleton())
        .bg(move || theme().muted)
}

/// `lines` lines of loading content.
pub fn skeleton_lines(lines: usize) -> impl IntoElement {
    view()
        .flex_col()
        .gap_2()
        .w_full()
        .children((0..lines).map(|_| {
            view()
                .w_full()
                .h(px(tokens::skeleton_height()))
                .rounded(tokens::radius_skeleton())
                .bg(move || theme().muted)
        }))
}
