//! Actions. Anything slow runs on a thread and sends `Update`s back.

pub mod ask;
pub mod lens;
pub mod ocr;
pub mod qr;

use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, mpsc};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Lens,
    Ask,
    Text,
    Qr,
}

impl Action {
    pub const ALL: &[Action] = &[Action::Lens, Action::Ask, Action::Text, Action::Qr];

    pub fn label(self) -> &'static str {
        match self {
            Action::Lens => "Lens",
            Action::Ask => "Zapytaj AI",
            Action::Text => "Tekst",
            Action::Qr => "QR",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Action::Lens => "system-search-symbolic",
            Action::Ask => "starred-symbolic",
            Action::Text => "format-justify-left-symbolic",
            Action::Qr => "view-grid-symbolic",
        }
    }
}

pub enum Update {
    Status(String),
    Text(String),
    Append(String),
    Link(String),
    Conversation(String),
    Close,
}

pub type Sender = mpsc::Sender<Update>;

/// pgid of the running tool (tesseract/claude) so we can kill it
#[derive(Clone, Default)]
pub struct Running(Arc<Mutex<Option<u32>>>);

impl Running {
    pub fn set(&self, pid: u32) {
        *self.0.lock().unwrap() = Some(pid);
    }

    pub fn clear(&self) {
        self.0.lock().unwrap().take();
    }

    pub fn kill(&self) {
        if let Some(pgid) = self.0.lock().unwrap().take() {
            let _ = Command::new("kill").arg("-TERM").arg(format!("-{pgid}")).status();
        }
    }
}

pub fn run_captured(cmd: &mut Command, running: &Running) -> Result<String, String> {
    let child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()
        .map_err(|e| e.to_string())?;
    running.set(child.id());
    let out = child.wait_with_output();
    running.clear();

    let out = out.map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_owned());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

pub fn is_url(s: &str) -> bool {
    s.starts_with("http://") || s.starts_with("https://")
}
