//! Progress bar: a `nsh_base` progress element styled with the theme tokens.
//!
//! `nsh_base::progress()` separates the track (`track_style`) and filled
//! indicator (`indicator_style`), so both must be sized explicitly for the bar
//! to draw. Supports static values (for demos) and reactive closures (for live
//! downloads), plus an indeterminate animated state while fetching metadata.

use std::time::Duration;

use nsh_base::theme;
use nsh_core::geometry::px;
use nsh_core::prelude::*;

use crate::ui::tokens;

/// Visual tone of a progress bar's filled indicator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProgressTone {
    /// Active transfer (the app's terracotta accent).
    #[default]
    Primary,
    /// Completed transfer.
    Success,
    /// Failed or stalled transfer.
    Danger,
}

/// A horizontal progress bar for a percentage in `0.0..=100.0`.
pub struct Progress {
    value: Box<dyn Fn() -> f32>,
    indeterminate: Box<dyn Fn() -> bool>,
    label: SharedString,
    tone: Box<dyn Fn() -> ProgressTone>,
}

/// A static progress bar at `percent` (`0.0..=100.0`), named `label` for screen readers.
pub fn progress(percent: f32, label: impl Into<SharedString>) -> Progress {
    let clamped = percent.clamp(0.0, 100.0);
    progress_live(move || clamped, label)
}

/// A reactive progress bar whose percentage (`0.0..=100.0`) updates live from `value`.
pub fn progress_live(
    value: impl Fn() -> f32 + 'static,
    label: impl Into<SharedString>,
) -> Progress {
    Progress {
        value: Box::new(value),
        indeterminate: Box::new(|| false),
        label: label.into(),
        tone: Box::new(ProgressTone::default),
    }
}

impl Progress {
    /// Sets a fixed semantic tone for the filled track.
    pub fn tone(mut self, tone: ProgressTone) -> Self {
        self.tone = Box::new(move || tone);
        self
    }

    /// Sets a reactive semantic tone for the filled track.
    pub fn tone_live(mut self, tone: impl Fn() -> ProgressTone + 'static) -> Self {
        self.tone = Box::new(tone);
        self
    }

    /// Marks the progress bar as indeterminate (unknown total, animated sweep).
    pub fn indeterminate_when(mut self, indeterminate: impl Fn() -> bool + 'static) -> Self {
        self.indeterminate = Box::new(indeterminate);
        self
    }
}

impl IntoElement for Progress {
    fn into_element(self) -> AnyElement {
        let value = std::rc::Rc::new(self.value);
        let indeterminate = std::rc::Rc::new(self.indeterminate);
        let tone = std::rc::Rc::new(self.tone);

        // Gentle breathe while indeterminate (only ticks while fetching metadata
        // and when the system does not request reduced motion).
        let bright = signal(true);
        let indet_tick = indeterminate.clone();
        effect(move || {
            if indet_tick() && !reduce_motion() {
                let handle = set_interval(Duration::from_millis(750), move || {
                    bright.update(|on| *on = !*on);
                });
                cleanup(move || handle.cancel());
            }
        });

        let label = self.label;
        let mode = computed(move || {
            let indet = indeterminate();
            let t = tone();
            let pulse = indet && !reduce_motion() && bright.get();
            (indet, t, pulse)
        });

        // `nsh_base::progress` evaluates `indicator_style` only on mount, so
        // rebuild the bar only on discrete state transitions (indeterminate /
        // tone / pulse), never on determinate percentage ticks.
        dynamic(move || {
            let (indet, t, pulse) = mode.get();
            let value = value.clone();
            let color = match t {
                ProgressTone::Primary => theme().primary,
                ProgressTone::Success => tokens::success(),
                ProgressTone::Danger => theme().destructive,
            };
            let track_bg = theme().muted;
            nsh_base::progress()
                .w_full()
                .value(move || value().clamp(0.0, 100.0))
                .indeterminate(indet)
                .accessibility_label(label.clone())
                .track_style(move |track| {
                    track
                        .w_full()
                        .h(px(tokens::progress_height()))
                        .rounded_full()
                        .overflow_hidden()
                        .bg(track_bg)
                })
                .indicator_style(move |indicator| {
                    let styled = indicator
                        .h_full()
                        .rounded_full()
                        .bg(color)
                        .transition_all()
                        .duration(if indet { 700.0 } else { tokens::motion_base() })
                        .ease_in_out();
                    if indet {
                        let alpha = if reduce_motion() {
                            0.35
                        } else if pulse {
                            0.45
                        } else {
                            0.15
                        };
                        styled.w_full().opacity(alpha)
                    } else {
                        styled
                    }
                })
        })
        .into_element()
    }
}
