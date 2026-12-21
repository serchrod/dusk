use gtk4::{glib, prelude::*};
use gtk4_layer_shell::{Edge, LayerShell};
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Slide {
    pub open: Cell<bool>,
    pub duration_ms: Cell<u32>,
    progress: Cell<f64>,
    timer: Cell<Option<glib::SourceId>>,
}

fn position(progress: f64, height: i32) -> i32 {
    let eased = progress * progress * (3.0 - 2.0 * progress);
    ((eased - 1.0) * f64::from(height)).round() as i32
}

impl Slide {
    pub fn finish_open(&self, window: &gtk4::Window) {
        if let Some(timer) = self.timer.take() {
            timer.remove();
        }
        self.progress.set(1.);
        window.set_margin(Edge::Top, 0);
    }
    pub fn move_to(self: &Rc<Self>, window: &gtk4::Window, open: bool) {
        if self.open.replace(open) == open {
            if open {
                window.present();
            }
            return;
        }
        if let Some(timer) = self.timer.take() {
            timer.remove();
        }
        let duration = self.duration_ms.get();
        let target = if open { 1.0 } else { 0.0 };
        if duration == 0
            || !window.is_layer_window()
            || window.is_anchor(Edge::Bottom)
            || !window.settings().is_gtk_enable_animations()
        {
            self.progress.set(target);
            if window.is_layer_window() {
                window.set_margin(Edge::Top, 0);
            }
            if open {
                window.present();
            } else {
                window.set_visible(false);
            }
            return;
        }

        // Move the entire layer, keeping VTE's rows and columns fixed.
        let height = window.default_height().max(1);
        let start = self.progress.get();
        window.set_margin(Edge::Top, position(start, height));
        if open {
            window.present();
        }
        let slide = self.clone();
        let weak = window.downgrade();
        let started = Instant::now();
        // Offscreen surfaces may stop receiving frame callbacks.
        let timer = glib::timeout_add_local(Duration::from_millis(8), move || {
            let Some(window) = weak.upgrade() else {
                slide.timer.take();
                return glib::ControlFlow::Break;
            };
            let elapsed = started.elapsed().as_secs_f64() * 1000.0 / f64::from(duration);
            let progress = (start + if open { elapsed } else { -elapsed }).clamp(0.0, 1.0);
            slide.progress.set(progress);
            window.set_margin(Edge::Top, position(progress, height));
            if progress == target {
                slide.timer.take();
                if !open {
                    window.set_visible(false);
                }
                glib::ControlFlow::Break
            } else {
                glib::ControlFlow::Continue
            }
        });
        self.timer.set(Some(timer));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn smooth_and_symmetric() {
        assert_eq!(position(0., 460), -460);
        assert_eq!(position(0.5, 460), -230);
        assert_eq!(position(1., 460), 0);
        assert!(position(0.1, 460) < -440);
        assert!(position(0.9, 460) > -20);
    }
}
