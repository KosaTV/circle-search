use std::process::Command;

pub fn notify(message: &str) {
    let _ = Command::new("notify-send").args(["Circle to Search", message]).spawn();
}
