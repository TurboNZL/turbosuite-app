//! Does what the core says a sentence means, reports back, and says the answer.

use crate::{Suite, system};
use serde_json::{Value, json};
use std::sync::{Arc, mpsc::Receiver};
use std::time::Duration;

pub enum Job {
    Hear { text: String, spoken: bool, also: Option<String>, woke: bool },
    /// somebody put a sentence right: it is remembered, and done as it was meant
    Fix { id: u64, text: String },
}

pub fn start(suite: &Arc<Suite>, jobs: Receiver<Job>) {
    let s = suite.clone();
    std::thread::spawn(move || {
        for job in jobs {
            match job {
                Job::Hear { text, spoken, also, woke } => hear(&s, &text, spoken, also, woke),
                Job::Fix { id, text } => { s.ask("fix", json!({ "id": id, "text": text })); hear(&s, &text, false, None, false) }
            }
        }
    });
    let s = suite.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(1));
        let a = s.ask("timer_done", json!({ "now": system::now() }));
        if let Some(text) = a["say"].as_str() { s.ear.beep(&s); s.tell(text); s.mouth.say(&s, text, false) }
    });
}

pub fn hear(suite: &Arc<Suite>, text: &str, spoken: bool, also: Option<String>, woke: bool) {
    let (time, date) = (system::date("+%-I:%M %p"), system::date("+%A %-d %B"));
    let mut a = suite.ask("heard", json!({ "text": text, "spoken": spoken, "also": also, "woke": woke, "car": false, "now": system::now(), "time": time, "date": date }));
    // each step ends in something to say; the count is only there so that a mistake cannot go round for ever
    for _ in 0..12 {
        suite.paint();
        let done = |ok: bool, say: Option<&str>| suite.ask("ran", json!({ "id": a["id"], "ok": ok, "say": say, "now": system::now() }));
        a = match a["do"].as_str().unwrap_or("") {
            "gemini" => {
                std::thread::sleep(Duration::from_millis(a["wait"].as_u64().unwrap_or(0)));
                let (status, body) = gemini(&a);
                suite.ask("gemini", json!({ "id": a["id"], "status": status, "body": body, "now": system::now() }))
            }
            "open" => done(system::open(a["package"].as_str().unwrap_or("")), None),
            "navigate" => {
                let place = a["place"].as_str().unwrap_or("");
                done(system::browse_ok(&format!("https://www.google.com/maps/search/?api=1&query={}", system::encode(place))), None)
            }
            "torch" => done(false, Some("This computer has no torch")),
            // the other apps take no commands on a computer
            "run" => done(false, None),
            "say" => {
                let text = a["say"].as_str().unwrap_or("");
                if spoken || suite.ask("state", json!({}))["speak_typed"] == true { suite.mouth.say(suite, text, spoken && text.trim_end().ends_with('?')) }
                break
            }
            _ => { suite.mouth.hush(); break }
        };
    }
    suite.paint();
}

fn gemini(a: &Value) -> (u16, Value) {
    let url = format!("https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent", a["model"].as_str().unwrap_or(""));
    let agent = ureq::Agent::new_with_config(ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(6))).timeout_global(Some(Duration::from_secs(20))).http_status_as_error(false).build());
    match agent.post(&url).header("Content-Type", "application/json").header("x-goog-api-key", a["key"].as_str().unwrap_or("")).send(a["body"].to_string()) {
        Ok(mut r) => (r.status().as_u16(), r.body_mut().read_to_string().ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| json!({}))),
        Err(_) => (0, json!({})),
    }
}
