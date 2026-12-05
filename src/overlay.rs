//! Fullscreen layer-shell window on every monitor + shared state

use crate::capture::{Rect, Screenshot};
use crate::lasso::{self, Lasso};
use gtk::prelude::*;
use gtk::{cairo, gdk, glib};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::RefCell;
use std::rc::Rc;

struct Screen {
    window: gtk::ApplicationWindow,
    rect: Rect,
    canvas: gtk::DrawingArea,
    hint: gtk::Label,
}

struct Selection {
    screen: usize,
    lasso: Lasso,
}

#[derive(Default)]
struct State {
    stroke: Option<(usize, Lasso)>,
    selection: Option<Selection>,
}

pub struct Session {
    app: gtk::Application,
    shot: Screenshot,
    screens: RefCell<Vec<Screen>>,
    state: RefCell<State>,
}

impl Session {
    pub fn start(app: &gtk::Application) -> Result<Rc<Self>, String> {
        let display = gdk::Display::default().ok_or("Brak połączenia z ekranem")?;
        let monitors: Vec<gdk::Monitor> = display.monitors().iter().filter_map(Result::ok).collect();
        if monitors.is_empty() {
            return Err("Nie znaleziono żadnego monitora".into());
        }

        let cache_dir = glib::user_cache_dir().join("circle-search");
        std::fs::create_dir_all(&cache_dir).map_err(|e| e.to_string())?;
        let shot = Screenshot::take(&cache_dir, &monitors)?;
        load_css(&display);

        let session =
            Rc::new(Self { app: app.clone(), shot, screens: RefCell::default(), state: RefCell::default() });
        let screens = monitors.iter().enumerate().map(|(i, m)| session.build_screen(i, m)).collect();
        session.screens.replace(screens);
        for screen in session.screens.borrow().iter() {
            screen.window.present();
        }

        #[cfg(debug_assertions)]
        session.debug_select();

        Ok(session)
    }

    pub fn close(&self) {
        for screen in self.screens.borrow().iter() {
            screen.window.set_visible(false);
        }
        self.app.quit();
    }

    fn build_screen(self: &Rc<Self>, index: usize, monitor: &gdk::Monitor) -> Screen {
        let rect = Rect::of_monitor(monitor);

        let window = gtk::ApplicationWindow::new(&self.app);
        window.add_css_class("circle-search");
        window.init_layer_shell();
        window.set_namespace(Some("circle-search"));
        window.set_layer(Layer::Overlay);
        for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
            window.set_anchor(edge, true);
        }
        window.set_exclusive_zone(-1);
        window.set_keyboard_mode(KeyboardMode::Exclusive);
        window.set_monitor(Some(monitor));

        let overlay = gtk::Overlay::new();

        let background = gtk::Picture::for_paintable(&self.shot.texture_for(rect));
        background.set_content_fit(gtk::ContentFit::Fill);
        overlay.set_child(Some(&background));

        let dim = gtk::Box::new(gtk::Orientation::Vertical, 0);
        dim.add_css_class("dim");
        dim.set_can_target(false);
        overlay.add_overlay(&dim);

        let canvas = gtk::DrawingArea::new();
        overlay.add_overlay(&canvas);

        let hint = gtk::Label::new(Some("Zakresl cos aby wyszukac  ·  Esc - zamknij"));
        hint.add_css_class("hint");
        hint.set_halign(gtk::Align::Center);
        hint.set_valign(gtk::Align::Start);
        hint.set_margin_top(28);
        hint.set_can_target(false);
        overlay.add_overlay(&hint);

        window.set_child(Some(&overlay));

        let weak = Rc::downgrade(self);
        canvas.set_draw_func(move |_, cr, _, _| {
            if let Some(session) = weak.upgrade() {
                session.draw(index, cr);
            }
        });
        // gradient is animated
        let weak = Rc::downgrade(self);
        canvas.add_tick_callback(move |canvas, _| match weak.upgrade() {
            Some(session) => {
                if session.has_stroke_on(index) {
                    canvas.queue_draw();
                }
                glib::ControlFlow::Continue
            }
            None => glib::ControlFlow::Break,
        });

        let drag = gtk::GestureDrag::new();
        let weak = Rc::downgrade(self);
        drag.connect_drag_begin(move |_, x, y| {
            if let Some(session) = weak.upgrade() {
                session.begin_stroke(index, x, y);
            }
        });
        let weak = Rc::downgrade(self);
        drag.connect_drag_update(move |gesture, dx, dy| {
            if let (Some(session), Some((x, y))) = (weak.upgrade(), gesture.start_point()) {
                session.extend_stroke(x + dx, y + dy);
            }
        });
        let weak = Rc::downgrade(self);
        drag.connect_drag_end(move |_, _, _| {
            if let Some(session) = weak.upgrade() {
                session.finish_stroke();
            }
        });
        canvas.add_controller(drag);

        let keys = gtk::EventControllerKey::new();
        let weak = Rc::downgrade(self);
        keys.connect_key_pressed(move |_, key, _, _| {
            if key != gdk::Key::Escape {
                return glib::Propagation::Proceed;
            }
            if let Some(session) = weak.upgrade() {
                session.close();
            }
            glib::Propagation::Stop
        });
        window.add_controller(keys);

        Screen { window, rect, canvas, hint }
    }

    // --- drawing the selection -------------------------------------------

    fn has_stroke_on(&self, index: usize) -> bool {
        let state = self.state.borrow();
        state.stroke.as_ref().is_some_and(|(i, _)| *i == index)
            || state.selection.as_ref().is_some_and(|s| s.screen == index)
    }

    fn draw(&self, index: usize, cr: &cairo::Context) {
        let state = self.state.borrow();
        let t = glib::monotonic_time() as f64 / 1e6;

        if let Some(sel) = state.selection.as_ref().filter(|s| s.screen == index) {
            // undimmed selection
            let rect = self.screens.borrow()[index].rect;
            let _ = cr.save();
            sel.lasso.trace(cr, true);
            cr.clip();
            let _ = self.shot.paint(cr, rect);
            let _ = cr.restore();
            lasso::draw_glow(cr, &sel.lasso, true, t);
        }
        if let Some((i, stroke)) = &state.stroke {
            if *i == index {
                lasso::draw_glow(cr, stroke, false, t);
            }
        }
    }

    fn begin_stroke(&self, index: usize, x: f64, y: f64) {
        {
            let mut state = self.state.borrow_mut();
            state.stroke = Some((index, Lasso::new(x, y)));
            state.selection = None;
        }
        for screen in self.screens.borrow().iter() {
            screen.canvas.queue_draw();
        }
    }

    fn extend_stroke(&self, x: f64, y: f64) {
        if let Some((_, stroke)) = self.state.borrow_mut().stroke.as_mut() {
            stroke.push(x, y);
        }
    }

    fn finish_stroke(&self) {
        let Some((index, stroke)) = self.state.borrow_mut().stroke.take() else { return };
        if stroke.is_click() {
            return;
        }
        let lasso = stroke.finish();
        let screens = self.screens.borrow();
        let screen = &screens[index];
        screen.hint.set_visible(false);
        drop(screens);

        self.state.borrow_mut().selection = Some(Selection { screen: index, lasso });
    }

    /// for testing: CIRCLE_SEARCH_SELECT="screen,x,y,w,h[,action]"
    #[cfg(debug_assertions)]
    fn debug_select(self: &Rc<Self>) {
        let Ok(spec) = std::env::var("CIRCLE_SEARCH_SELECT") else { return };
        let parts: Vec<&str> = spec.split(',').map(str::trim).collect();
        let nums: Vec<f64> = parts.iter().take(5).filter_map(|p| p.parse().ok()).collect();
        if nums.len() != 5 {
            eprintln!("CIRCLE_SEARCH_SELECT: expected screen,x,y,w,h[,action]");
            return;
        }

        let weak = Rc::downgrade(self);
        glib::timeout_add_local_once(std::time::Duration::from_millis(500), move || {
            let Some(session) = weak.upgrade() else { return };
            let (screen, x, y, w, h) = (nums[0] as usize, nums[1], nums[2], nums[3], nums[4]);
            let (cx, cy) = (x + w / 2.0, y + h / 2.0);
            session.begin_stroke(screen, cx + w / 2.0, cy);
            for step in 1..=48 {
                let a = step as f64 / 48.0 * std::f64::consts::TAU;
                session.extend_stroke(cx + a.cos() * w / 2.0, cy + a.sin() * h / 2.0);
            }
            session.finish_stroke();
        });
    }
}

fn load_css(display: &gdk::Display) {
    let provider = gtk::CssProvider::new();
    provider.load_from_string(include_str!("style.css"));
    // +10 so my gtk.css doesn't override it
    gtk::style_context_add_provider_for_display(display, &provider, gtk::STYLE_PROVIDER_PRIORITY_USER + 10);
}
