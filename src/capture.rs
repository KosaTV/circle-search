
use gtk::prelude::*;
use gtk::{cairo, gdk, glib};
use std::path::Path;
use std::process::Command;

/// logical coords
#[derive(Clone, Copy, Debug, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn of_monitor(m: &gdk::Monitor) -> Self {
        let g = m.geometry();
        Self { x: g.x() as f64, y: g.y() as f64, w: g.width() as f64, h: g.height() as f64 }
    }

    pub fn translate(self, dx: f64, dy: f64) -> Self {
        Self { x: self.x + dx, y: self.y + dy, ..self }
    }
}

pub struct Screenshot {
    surface: cairo::ImageSurface,
    // top-left of the whole desktop (logical)
    origin: (f64, f64),
    // px per logical px
    scale: f64,
}

impl Screenshot {
    /// Screenshot of all outputs with cosmic-screenshot. The png is removed right after loading.
    pub fn take(dir: &Path, monitors: &[gdk::Monitor]) -> Result<Self, String> {
        let out = Command::new("cosmic-screenshot")
            .args(["--interactive=false", "--modal=false", "--notify=false", "--save-dir"])
            .arg(dir)
            .output()
            .map_err(|e| format!("cosmic-screenshot: {e}"))?;
        let path = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        if !out.status.success() || path.is_empty() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(format!("Nie udało się zrobić zrzutu ekranu: {}", err.trim()));
        }

        let surface = std::fs::File::open(&path)
            .map_err(|e| e.to_string())
            .and_then(|mut f| cairo::ImageSurface::create_from_png(&mut f).map_err(|e| e.to_string()));
        let _ = std::fs::remove_file(&path);
        let surface = surface?;

        let desktop = desktop_bounds(monitors);
        Ok(Self { scale: surface.width() as f64 / desktop.w, origin: (desktop.x, desktop.y), surface })
    }

    fn to_pixels(&self, r: Rect) -> Rect {
        Rect {
            x: (r.x - self.origin.0) * self.scale,
            y: (r.y - self.origin.1) * self.scale,
            w: r.w * self.scale,
            h: r.h * self.scale,
        }
    }

    // texture instead of painting with cairo every frame (was laggy on 240hz)
    pub fn texture_for(&self, monitor: Rect) -> gdk::Texture {
        let px = self.to_pixels(monitor);
        let (sw, sh) = (self.surface.width(), self.surface.height());
        let x = (px.x.round() as i32).clamp(0, sw - 1);
        let y = (px.y.round() as i32).clamp(0, sh - 1);
        let w = (px.w.round() as i32).min(sw - x);
        let h = (px.h.round() as i32).min(sh - y);

        let stride = self.surface.stride() as usize;
        let row_len = w as usize * 4;
        let mut pixels = Vec::with_capacity(row_len * h as usize);
        let _ = self.surface.with_data(|data| {
            for row in y..y + h {
                let start = row as usize * stride + x as usize * 4;
                pixels.extend_from_slice(&data[start..start + row_len]);
            }
        });

        // cairo ARGB32 = premultiplied BGRA on little endian
        let bytes = glib::Bytes::from_owned(pixels);
        gdk::MemoryTexture::new(w, h, gdk::MemoryFormat::B8g8r8a8Premultiplied, &bytes, row_len).upcast()
    }

    pub fn paint(&self, cr: &cairo::Context, monitor: Rect) -> Result<(), cairo::Error> {
        let px = self.to_pixels(monitor);
        cr.scale(1.0 / self.scale, 1.0 / self.scale);
        cr.set_source_surface(&self.surface, -px.x, -px.y)?;
        cr.paint()
    }


    /// `area` in desktop coords, zoom > 1 for ocr / small qr codes
    pub fn crop(&self, area: Rect, zoom: f64) -> Result<cairo::ImageSurface, cairo::Error> {
        let px = self.to_pixels(area);
        let w = ((px.w * zoom).round() as i32).max(1);
        let h = ((px.h * zoom).round() as i32).max(1);
        let out = cairo::ImageSurface::create(cairo::Format::Rgb24, w, h)?;
        let cr = cairo::Context::new(&out)?;
        cr.scale(zoom, zoom);
        cr.set_source_surface(&self.surface, -px.x, -px.y)?;
        cr.source().set_filter(cairo::Filter::Best);
        cr.paint()?;
        drop(cr);
        Ok(out)
    }
}

pub fn save_png(surface: &cairo::ImageSurface, path: &Path) -> Result<(), String> {
    let mut f = std::fs::File::create(path).map_err(|e| e.to_string())?;
    surface.write_to_png(&mut f).map_err(|e| e.to_string())
}

fn desktop_bounds(monitors: &[gdk::Monitor]) -> Rect {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for r in monitors.iter().map(Rect::of_monitor) {
        x0 = x0.min(r.x);
        y0 = y0.min(r.y);
        x1 = x1.max(r.x + r.w);
        y1 = y1.max(r.y + r.h);
    }
    Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
}
