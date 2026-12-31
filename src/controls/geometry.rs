//! One local coordinate system for paint, pointer, touch and focus outlines.
use super::{Division, Shape, Style};
use std::f32::consts::{FRAC_PI_2, TAU};

impl Style {
    /// Only the projected footprint is constrained. Keep the authored dimensions.
    pub fn toolbar_size(&self, division: Division, navigation: bool) -> (f32, f32) {
        let height = self.height.clamp(20, 32);
        let width = if division == Division::Wedges || self.shape == Shape::Circle {
            height
        } else if navigation {
            self.width.clamp(32, 60)
        } else {
            self.width
        };
        (width as f32, height as f32)
    }

    pub fn contains(&self, x: f32, y: f32, w: f32, h: f32) -> bool {
        if !(x >= 0. && x < w && y >= 0. && y < h && w.is_finite() && h.is_finite()) {
            return false;
        }
        let dx = x.min(w - x);
        let dy = y.min(h - y);
        let r = w.min(h) * 0.5;
        let a = r.min(self.radius as f32);
        match self.shape {
            Shape::Circle => (x - w / 2.).hypot(y - h / 2.) <= r,
            Shape::Bevel => dx + dy >= a,
            shape => {
                let radius = if shape == Shape::Capsule { r } else { a };
                (radius - dx).max(0.).hypot((radius - dy).max(0.)) <= radius
            },
        }
    }
}

impl Division {
    pub fn member(
        self,
        style: &Style,
        n: usize,
        (x, y): (f32, f32),
        (w, h): (f32, f32),
    ) -> Option<usize> {
        if n == 0 || !style.contains(x, y, w, h) {
            return None;
        }
        let fraction = match self {
            Self::Row => x / w,
            Self::Column => y / h,
            Self::Wedges => {
                let (dx, dy) = (x - w / 2., y - h / 2.);
                if dx.hypot(dy) > w.min(h) * 0.5 {
                    return None;
                }
                if dx == 0. && dy == 0. {
                    return Some(0);
                }
                (dy.atan2(dx) + FRAC_PI_2).rem_euclid(TAU) / TAU
            },
        };
        Some(((fraction * n as f32) as usize).min(n - 1))
    }
    pub fn center(self, i: usize, n: usize, w: f32, h: f32) -> (f32, f32) {
        let f = (i as f32 + 0.5) / n.max(1) as f32;
        match self {
            Self::Row => (f * w, h / 2.),
            Self::Column => (w / 2., f * h),
            Self::Wedges => {
                let angle = TAU * f - FRAC_PI_2;
                let r = w.min(h) * 0.3;
                (w * 0.5 + r * angle.cos(), h * 0.5 + r * angle.sin())
            },
        }
    }
}
