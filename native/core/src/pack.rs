//! A language: the words for numbers and time, the sentences for what the phone does itself, and what is said back. English is built in; the others
//! are files in `packs/` that the app downloads when somebody picks them.
use crate::sentence::Sentence;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize, Clone, Debug)]
pub struct Model { #[serde(default)] pub id: String, pub url: String, pub mb: u32, #[serde(default)] pub sha256: String }
#[derive(Deserialize, Clone, Debug)]
pub struct Wake { pub phrase: String, #[serde(default)] pub decoys: Vec<String> }

#[derive(Deserialize, Clone, Debug)]
pub struct Pack {
    pub code: String,
    pub name: String,
    /// what it is called in English, for Gemini
    pub english: String,
    pub locale: String,
    pub speech: Model,
    /// stronger models that read the finished sentence again, "good" and "best": one of them is used
    #[serde(default)] pub better: Vec<Model>,
    pub wake: Wake,
    pub numbers: BTreeMap<String, u64>,
    /// the numbers that double as "a": an hour
    #[serde(default)] pub ones: Vec<String>,
    #[serde(default)] pub join: Vec<String>,
    #[serde(default)] pub half: Vec<String>,
    pub units: BTreeMap<String, u64>,
    pub commands: BTreeMap<String, Vec<String>>,
    pub say: BTreeMap<String, String>,
}

/// What a pack has to have. A command without a sentence could never be reached, and a missing answer would be silence.
pub const COMMANDS: &[&str] = &["time", "date", "timer_set", "timer_cancel", "timer_left", "open", "home", "navigate", "torch_on", "torch_off", "stop"];
pub const SAY: &[&str] = &["time", "date", "timer_set", "timer_cancelled", "timer_none", "timer_left", "timer_done", "timer_unclear", "opening", "not_installed", "navigating", "no_home", "no_place", "torch_on", "torch_off", "unknown", "no_answer", "done", "failed", "hour", "hours", "minute", "minutes", "second", "seconds", "and"];

impl Pack {
    pub fn read(json: &str) -> Result<Pack, String> {
        let p: Pack = serde_json::from_str(json).map_err(|e| e.to_string())?;
        for c in COMMANDS { if p.commands.get(*c).is_none_or(Vec::is_empty) { return Err(format!("no sentence for {c}")) } }
        for s in SAY { if !p.say.contains_key(*s) { return Err(format!("nothing to say for {s}")) } }
        for s in p.commands.values().flatten() { Sentence::read(s).ok_or(format!("not a sentence: {s}"))?; }
        for m in std::iter::once(&p.speech).chain(&p.better) { if !m.url.starts_with("https://") { return Err("a model has to come over https".into()) } }
        Ok(p)
    }
    pub fn english() -> Pack { Pack::read(include_str!("../../../packs/en.json")).expect("the built-in language") }

    pub fn say(&self, id: &str, fill: &[(&str, &str)]) -> String {
        let mut t = self.say.get(id).cloned().unwrap_or_default();
        for (k, v) in fill { t = t.replace(&format!("{{{k}}}"), v) }
        t
    }
    /// "1 hour and 20 minutes"
    pub fn length(&self, secs: u64) -> String {
        let secs = if secs >= 3600 { (secs + 30) / 60 * 60 } else { secs };
        let all: Vec<String> = [(secs / 3600, "hour", "hours"), (secs / 60 % 60, "minute", "minutes"), (secs % 60, "second", "seconds")].iter()
            .filter(|(n, ..)| *n > 0).map(|(n, one, many)| format!("{n} {}", self.say[if *n == 1 { *one } else { *many }])).collect();
        if all.is_empty() { format!("0 {}", self.say["seconds"]) } else { all.join(&format!(" {} ", self.say["and"])) }
    }
}
