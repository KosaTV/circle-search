//! Text recognition with tesseract.

use super::{Running, Sender, Update, run_captured};
use crate::system;
use std::path::PathBuf;
use std::process::Command;

const LANGUAGES: &str = "pol+eng";

pub fn run(image: PathBuf, tx: Sender, running: Running) {
    std::thread::spawn(move || {
        let result = run_captured(
            Command::new("tesseract").arg(&image).arg("stdout").args(["-l", LANGUAGES]),
            &running,
        );
        let _ = std::fs::remove_file(&image);

        match result {
            Ok(text) if !text.trim().is_empty() => {
                let text = tidy(&text);
                system::copy_text(&text);
                if let Some(url) = find_url(&text) {
                    let _ = tx.send(Update::Link(url));
                }
                let _ = tx.send(Update::Status("Skopiowano do schowka ✓".into()));
                let _ = tx.send(Update::Text(text));
            }
            Ok(_) => {
                let _ = tx.send(Update::Status("Nie znaleziono tekstu w zaznaczeniu.".into()));
            }
            Err(e) => {
                let _ = tx.send(Update::Status(format!("Błąd OCR: {e}")));
            }
        }
    });
}

// tesseract adds a lot of empty lines
fn tidy(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    let mut out = lines.join("\n").trim().to_owned();
    while out.contains("\n\n\n") {
        out = out.replace("\n\n\n", "\n\n");
    }
    out
}

fn find_url(text: &str) -> Option<String> {
    let word = text.split_whitespace().find(|w| super::is_url(w) || w.starts_with("www."))?;
    let word = word.trim_end_matches(|c: char| ",.;:)]}\"'".contains(c));
    Some(if word.starts_with("www.") { format!("https://{word}") } else { word.to_owned() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tidy_collapses_blank_lines() {
        assert_eq!(tidy("a  \n\n\n\nb\n\n"), "a\n\nb");
    }

    #[test]
    fn finds_urls() {
        assert_eq!(find_url("see www.rust-lang.org."), Some("https://www.rust-lang.org".into()));
        assert_eq!(find_url("go to https://example.com/a?b=1, ok"), Some("https://example.com/a?b=1".into()));
        assert_eq!(find_url("nothing here"), None);
    }
}
