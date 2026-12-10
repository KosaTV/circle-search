//! "Zapytaj AI" - runs `claude -p` and streams the answer into the panel

use super::{Running, Sender, Update};
use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const MODEL: &str = "sonnet";

const DEFAULT_QUESTION: &str = "Co to jest? Rozpoznaj i opisz krótko, konkretnie. \
    Jeśli to tekst lub kod - wyjaśnij go, jeśli przedmiot/produkt - nazwij go \
    i podaj najważniejsze informacje.";

pub struct Request {
    pub image: PathBuf,
    pub question: Option<String>,
    /// session to --resume for follow-ups
    pub resume: Option<String>,
}

pub fn run(req: Request, tx: Sender, running: Running) {
    std::thread::spawn(move || {
        if let Err(e) = stream(&req, &tx, &running) {
            let _ = tx.send(Update::Status(e));
        }
        running.clear();
    });
}

fn prompt(req: &Request) -> String {
    let question = req.question.as_deref().unwrap_or(DEFAULT_QUESTION);
    if req.resume.is_some() {
        return question.to_owned();
    }
    format!(
        "Użytkownik zakreślił fragment ekranu. Obraz jest w pliku {} - najpierw obejrzyj go \
         narzędziem Read. Pytanie: {question}\n\nOdpowiadaj po polsku, zwięźle, zwykłym tekstem \
         (bez nagłówków i tabel markdown).",
        req.image.display()
    )
}

fn stream(req: &Request, tx: &Sender, running: &Running) -> Result<(), String> {
    let mut cmd = Command::new(claude_binary());
    cmd.arg("-p")
        .arg(prompt(req))
        .args(["--output-format", "stream-json", "--verbose", "--include-partial-messages"])
        .args(["--model", MODEL])
        .args(["--allowedTools", "Read", "WebSearch", "WebFetch"])
        .current_dir(req.image.parent().unwrap_or(Path::new("/")))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0);
    if let Some(id) = &req.resume {
        cmd.args(["--resume", id]);
    }

    let mut child = cmd.spawn().map_err(|e| format!("Nie można uruchomić claude: {e}"))?;
    running.set(child.id());
    let stdout = child.stdout.take().expect("stdout is piped");

    // new paragraph after a tool call, otherwise text gets glued together
    let mut wrote_text = false;
    let mut after_tool = false;

    for line in BufReader::new(stdout).lines() {
        let Ok(line) = line else { break };
        let Ok(event) = serde_json::from_str::<Value>(&line) else { continue };

        if let Some(id) = event["session_id"].as_str() {
            let _ = tx.send(Update::Conversation(id.to_owned()));
        }

        match event["type"].as_str() {
            Some("stream_event") => {
                let inner = &event["event"];
                match inner["type"].as_str() {
                    Some("content_block_start") if inner["content_block"]["type"] == "tool_use" => {
                        let status = match inner["content_block"]["name"].as_str() {
                            Some("Read") => "Oglądam obraz…",
                            Some("WebSearch") => "Szukam w sieci…",
                            Some("WebFetch") => "Czytam stronę…",
                            _ => "Pracuję…",
                        };
                        let _ = tx.send(Update::Status(status.into()));
                        after_tool = wrote_text;
                    }
                    Some("content_block_start") if inner["content_block"]["type"] == "text" => {
                        let _ = tx.send(Update::Status(String::new()));
                    }
                    Some("content_block_delta") => {
                        if let Some(text) = inner["delta"]["text"].as_str() {
                            if after_tool {
                                let _ = tx.send(Update::Append("\n\n".into()));
                                after_tool = false;
                            }
                            wrote_text = true;
                            let _ = tx.send(Update::Append(text.to_owned()));
                        }
                    }
                    _ => {}
                }
            }
            Some("result") => {
                let status = if event["is_error"].as_bool() == Some(true) {
                    format!("Błąd: {}", event["result"].as_str().unwrap_or("nieznany"))
                } else {
                    "Możesz dopytać w polu powyżej.".to_owned()
                };
                let _ = tx.send(Update::Status(status));
            }
            _ => {}
        }
    }

    let _ = child.wait();
    Ok(())
}

// PATH from the cosmic shortcut doesn't have ~/.local/bin
fn claude_binary() -> PathBuf {
    let local = gtk::glib::home_dir().join(".local/bin/claude");
    if local.exists() { local } else { PathBuf::from("claude") }
}
