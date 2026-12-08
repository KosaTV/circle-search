
use crate::capture::Rect;
use gtk::cairo;

// smaller than this = just a click
const MIN_SIZE: f64 = 12.0;

const COLORS: [(f64, f64, f64); 5] = [
    (0.26, 0.52, 0.96), // blue
    (0.92, 0.26, 0.21), // red
    (0.98, 0.74, 0.02), // yellow
    (0.20, 0.66, 0.33), // green
    (0.26, 0.52, 0.96), // back to blue so the gradient repeats seamlessly
];

#[derive(Clone)]
pub struct Lasso {
    points: Vec<(f64, f64)>,
}

impl Lasso {
    pub fn new(x: f64, y: f64) -> Self {
        Self { points: vec![(x, y)] }
    }

    pub fn push(&mut self, x: f64, y: f64) {
        let (lx, ly) = self.points[self.points.len() - 1];
        if (x - lx).hypot(y - ly) > 2.0 {
            self.points.push((x, y));
        }
    }

    pub fn bounds(&self) -> Rect {
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for &(x, y) in &self.points {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
        Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
    }

    pub fn is_click(&self) -> bool {
        let b = self.bounds();
        b.w < MIN_SIZE && b.h < MIN_SIZE
    }

    // quick drag = few points, makes a thin sliver instead of a loop.
    // just use the rect in that case
    pub fn finish(self) -> Self {
        if self.points.len() >= 6 {
            return self;
        }
        let b = self.bounds();
        Self { points: vec![(b.x, b.y), (b.x + b.w, b.y), (b.x + b.w, b.y + b.h), (b.x, b.y + b.h)] }
    }

    // smoothing: curve through midpoints of segments
    pub fn trace(&self, cr: &cairo::Context, closed: bool) {
        cr.new_path();
        let Some(&(x, y)) = self.points.first() else { return };
        cr.move_to(x, y);
        for pair in self.points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            cr.curve_to(a.0, a.1, a.0, a.1, (a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        }
        let (x, y) = self.points[self.points.len() - 1];
        cr.line_to(x, y);
        if closed {
            cr.close_path();
        }
    }
}

/// google colors gradient + glow, `t` in seconds (animation)
pub fn draw_glow(cr: &cairo::Context, lasso: &Lasso, closed: bool, t: f64) {
    let period = 420.0;
    let shift = (t * 260.0) % period;
    let gradient = cairo::LinearGradient::new(shift, shift * 0.35, shift + period, (shift + period) * 0.35);
    for (i, (r, g, b)) in COLORS.iter().enumerate() {
        gradient.add_color_stop_rgb(i as f64 / (COLORS.len() - 1) as f64, *r, *g, *b);
    }
    gradient.set_extend(cairo::Extend::Repeat);

    let _ = cr.save();
    cr.set_line_join(cairo::LineJoin::Round);
    cr.set_line_cap(cairo::LineCap::Round);
    lasso.trace(cr, closed);

    // glow
    for (width, alpha) in [(16.0, 0.16), (9.0, 0.3)] {
        cr.push_group();
        let _ = cr.set_source(&gradient);
        cr.set_line_width(width);
        let _ = cr.stroke_preserve();
        let _ = cr.pop_group_to_source();
        let _ = cr.paint_with_alpha(alpha);
    }

    let _ = cr.set_source(&gradient);
    cr.set_line_width(4.0);
    let _ = cr.stroke_preserve();
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.55);
    cr.set_line_width(1.2);
    let _ = cr.stroke();
    let _ = cr.restore();
}
