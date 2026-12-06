mod actions;
mod capture;
mod lasso;
mod overlay;
mod panel;
mod system;

use gtk::glib;
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

const APP_ID: &str = "dev.jacobchodubski.CircleSearch";

fn main() -> glib::ExitCode {
    let app = gtk::Application::builder().application_id(APP_ID).build();
    let session: Rc<RefCell<Option<Rc<overlay::Session>>>> = Rc::default();

    app.connect_activate(move |app| {
        // shortcut pressed again while open -> close
        if let Some(s) = session.borrow().as_ref() {
            s.close();
            return;
        }
        match overlay::Session::start(app) {
            Ok(s) => *session.borrow_mut() = Some(s),
            Err(err) => {
                system::notify(&err);
                app.quit();
            }
        }
    });

    app.run()
}
