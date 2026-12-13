use gtk::prelude::*;
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::process::Command;
use std::process::Stdio;

pub fn notify(message: &str) {
    let _ = Command::new("notify-send").args(["Circle to Search", message]).spawn();
}

// gtk clipboard dies with the window, wl-copy keeps it
pub fn copy_text(text: &str) {
    // wl-copy stays in background, don't give it our stdout
    let child = Command::new("wl-copy")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn();
    match child {
        Ok(mut child) => {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            let _ = child.wait();
        }
        Err(_) => {
            if let Some(display) = gtk::gdk::Display::default() {
                display.clipboard().set_text(text);
            }
        }
    }
}

pub fn open_uri(uri: &str) {
    let _ = Command::new("xdg-open")
        .arg(uri)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn();
}
