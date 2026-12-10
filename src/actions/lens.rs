//! Google Lens search for the selection.

use super::{Running, Sender, Update, run_captured};
use crate::system;
use std::path::PathBuf;
use std::process::Command;

const UPLOAD_URL: &str = "https://lens.google.com/v3/upload";
const USER_AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36";

pub fn run(image: PathBuf, tx: Sender, running: Running) {
    std::thread::spawn(move || {
        let url = format!("{UPLOAD_URL}?hl=pl&ep=gsbubb&st={}", gtk::glib::real_time() / 1000);
        let redirect = run_captured(
            Command::new("curl")
                .args(["-s", "-m", "20", "-o", "/dev/null", "-w", "%{redirect_url}", "-A", USER_AGENT, "-F"])
                .arg(format!("encoded_image=@{};type=image/png", image.display()))
                .arg(url),
            &running,
        );
        match redirect {
            Ok(results) if super::is_url(results.trim()) => {
                system::open_uri(results.trim());
                let _ = tx.send(Update::Close);
            }
            _ => {
                let _ = tx.send(Update::Status("Nie udało się wysłać do Google Lens.".into()));
            }
        }
    });
}
