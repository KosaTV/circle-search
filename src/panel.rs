//! Panel under the selection: action buttons, question field, result.

use crate::actions::Action;
use crate::capture::Rect;
use crate::system;
use gtk::pango;
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

pub const WIDTH: i32 = 480;
const GAP: f64 = 14.0;
const SCREEN_MARGIN: f64 = 16.0;

pub enum Event {
    Action(Action),
    Ask(String),
    OpenLink(String),
}

pub struct Panel {
    pub root: gtk::Box,
    entry: gtk::Entry,
    status: gtk::Label,
    result: gtk::Label,
    scroll: gtk::ScrolledWindow,
    footer: gtk::Box,
    copy: gtk::Button,
    open_link: gtk::Button,
    link: RefCell<Option<String>>,
}

impl Panel {
    pub fn new(on_event: Rc<dyn Fn(Event)>) -> Rc<Self> {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        root.add_css_class("panel");
        root.set_size_request(WIDTH, -1);
        root.set_halign(gtk::Align::Start);
        root.set_valign(gtk::Align::Start);
        root.set_visible(false);

        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        buttons.set_homogeneous(true);
        for &action in Action::ALL {
            let button = action_button(action);
            let on_event = on_event.clone();
            button.connect_clicked(move |_| on_event(Event::Action(action)));
            buttons.append(&button);
        }
        root.append(&buttons);

        let entry = gtk::Entry::new();
        entry.set_placeholder_text(Some("Zapytaj o zaznaczenie…  (Enter)"));
        let on_ask = on_event.clone();
        entry.connect_activate(move |entry| {
            let question = entry.text().trim().to_owned();
            if !question.is_empty() {
                entry.set_text("");
                on_ask(Event::Ask(question));
            }
        });
        root.append(&entry);

        let status = gtk::Label::new(None);
        status.add_css_class("status");
        status.set_xalign(0.0);
        status.set_wrap(true);
        status.set_visible(false);
        root.append(&status);

        let result = gtk::Label::new(None);
        result.add_css_class("result");
        result.set_xalign(0.0);
        result.set_yalign(0.0);
        result.set_wrap(true);
        result.set_wrap_mode(pango::WrapMode::WordChar);
        result.set_selectable(true);
        // otherwise label wants the full width of the longest line
        result.set_max_width_chars(1);
        result.set_hexpand(true);

        let scroll = gtk::ScrolledWindow::new();
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroll.set_propagate_natural_height(true);
        scroll.set_max_content_height(360);
        scroll.set_child(Some(&result));
        scroll.set_visible(false);
        root.append(&scroll);

        let footer = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        footer.set_halign(gtk::Align::End);
        footer.set_visible(false);
        let open_link = small_button("Otwórz link");
        open_link.set_visible(false);
        let copy = small_button("Kopiuj");
        footer.append(&open_link);
        footer.append(&copy);
        root.append(&footer);

        let panel = Rc::new(Self {
            root,
            entry,
            status,
            result,
            scroll,
            footer,
            copy,
            open_link,
            link: RefCell::default(),
        });

        let weak = Rc::downgrade(&panel);
        panel.copy.connect_clicked(move |button| {
            if let Some(panel) = weak.upgrade() {
                system::copy_text(&panel.result.text());
                button.set_label("Skopiowano ✓");
            }
        });
        let weak = Rc::downgrade(&panel);
        panel.open_link.connect_clicked(move |_| {
            if let Some(url) = weak.upgrade().and_then(|p| p.link.borrow().clone()) {
                on_event(Event::OpenLink(url));
            }
        });

        panel
    }

    pub fn show_at(&self, sel: Rect, screen_w: f64, screen_h: f64) {
        let max_left = (screen_w - WIDTH as f64 - SCREEN_MARGIN).max(SCREEN_MARGIN);
        let left = (sel.x + sel.w / 2.0 - WIDTH as f64 / 2.0).clamp(SCREEN_MARGIN, max_left);
        self.root.set_margin_start(left as i32);

        let below = screen_h - (sel.y + sel.h) - GAP - 24.0;
        let above = sel.y - GAP - 24.0;
        let room = if below >= 300.0 || below >= above {
            self.root.set_valign(gtk::Align::Start);
            self.root.set_margin_top((sel.y + sel.h + GAP).min(screen_h - 160.0) as i32);
            self.root.set_margin_bottom(0);
            below
        } else {
            // anchored at the bottom so it grows up
            self.root.set_valign(gtk::Align::End);
            self.root.set_margin_bottom((screen_h - sel.y + GAP) as i32);
            self.root.set_margin_top(0);
            above
        };
        // 175 ~ buttons + entry + footer
        self.scroll.set_max_content_height((room - 175.0).clamp(90.0, 420.0) as i32);

        self.clear(true);
        self.root.set_visible(true);
        self.entry.grab_focus();
    }

    pub fn hide(&self) {
        self.root.set_visible(false);
    }

    pub fn clear(&self, clear_text: bool) {
        if clear_text {
            self.set_text("");
        }
        self.set_status("");
        self.copy.set_label("Kopiuj");
        self.open_link.set_visible(false);
        self.link.replace(None);
    }

    pub fn set_status(&self, text: &str) {
        self.status.set_text(text);
        self.status.set_visible(!text.is_empty());
    }

    pub fn set_text(&self, text: &str) {
        self.result.set_text(text);
        self.scroll.set_visible(!text.is_empty());
        self.footer.set_visible(!text.is_empty());
    }

    pub fn append(&self, text: &str) {
        let mut all = self.result.text().to_string();
        all.push_str(text);
        self.set_text(&all);
        // scroll to bottom, idle so the label is resized first
        let adj = self.scroll.vadjustment();
        gtk::glib::idle_add_local_once(move || adj.set_value(adj.upper()));
    }

    pub fn set_link(&self, url: String) {
        self.link.replace(Some(url));
        self.open_link.set_visible(true);
        self.footer.set_visible(true);
    }
}

fn action_button(action: Action) -> gtk::Button {
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 7);
    content.set_halign(gtk::Align::Center);
    content.append(&gtk::Image::from_icon_name(action.icon()));
    content.append(&gtk::Label::new(Some(action.label())));

    let button = gtk::Button::new();
    button.set_child(Some(&content));
    button.add_css_class("action");
    if action == Action::Lens {
        button.add_css_class("lens");
    }
    // don't steal focus from the entry
    button.set_focusable(false);
    button
}

fn small_button(label: &str) -> gtk::Button {
    let button = gtk::Button::with_label(label);
    button.add_css_class("small");
    button.set_focusable(false);
    button
}
