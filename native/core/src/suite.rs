//! The TurboSuite apps: which there are, what each one offers, and what the user allowed. Nothing is connected until the user says so.
use crate::sentence::{Sentence, words};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub struct Known { pub id: &'static str, pub name: &'static str, pub packages: &'static [&'static str], pub repo: &'static str, pub about: &'static str }
/// The first package is the one a new install gets.
pub const KNOWN: &[Known] = &[
    Known { id: "music", name: "TurboMusic", packages: &["app.turbomusic.android", "app.turbomusic.next"], repo: "turbomusic", about: "Your music library" },
    Known { id: "keep", name: "TurboKeep", packages: &["turbonzl.turbokeep.android", "app.turbokeep.android"], repo: "turbokeep", about: "Notes and tasks" },
    Known { id: "pantry", name: "TurboPantry", packages: &["nz.turbo.turbopantry", "turbonzl.turbopantry.android"], repo: "turbopantry", about: "Shopping lists and recipes" },
    Known { id: "viewer", name: "TurboViewer", packages: &["turbonzl.turboviewer.android"], repo: "turboviewer", about: "Videos, with your own statistics" },
    Known { id: "cut", name: "TurboCut", packages: &["com.turbonzl.turbocut"], repo: "turbocut", about: "Video editor" },
    Known { id: "box", name: "TurboBox", packages: &["app.turbobox"], repo: "turbobox", about: "Your web pages in one place" },
];
/// This app itself, for its own updates.
pub const SELF: &str = "suite";
pub const SELF_REPO: &str = "turbosuite-app";

pub fn known(id: &str) -> Option<&'static Known> { KNOWN.iter().find(|k| k.id == id) }

/// One command an app offers.
#[derive(Clone, Debug)]
pub struct Command { pub id: String, pub texts: Vec<String>, pub sentences: Vec<Sentence>, pub private: bool }

/// An app as it is on this phone.
#[derive(Clone, Debug, Default)]
pub struct Here { pub package: String, pub version: String, pub name: String, pub commands: Vec<Command> }

/// What an app said about itself. Commands that cannot be read are left out, not the whole app.
pub fn commands(describe: &Value) -> Vec<Command> {
    describe["commands"].as_array().into_iter().flatten().filter_map(|c| {
        let id = c["id"].as_str().filter(|s| !s.is_empty() && s.len() < 60)?.to_string();
        let texts: Vec<String> = c["sentences"].as_array()?.iter().filter_map(|s| s.as_str()).filter(|s| s.len() < 300).take(40).map(str::to_string).collect();
        let sentences: Vec<Sentence> = texts.iter().filter_map(|s| Sentence::read(s)).collect();
        // reading something of the user's aloud is private unless the app says it is not
        let private = c["private"].as_bool().unwrap_or(id.starts_with("read"));
        (!sentences.is_empty()).then_some(Command { id, texts, sentences, private })
    }).take(100).collect()
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Allowed { pub connected: bool, pub share: bool }

/// The app, the command and the words that go with it. A longer, more exact sentence wins; on a tie the app that comes first.
pub fn best<'a>(apps: &'a [(String, Here)], said: &[String]) -> Option<(&'a str, &'a Command, BTreeMap<String, String>, i32)> {
    let mut best: Option<(&str, &Command, BTreeMap<String, String>, i32)> = None;
    for (id, app) in apps { for c in &app.commands { for s in &c.sentences {
        if let Some(f) = s.find(said) { if best.as_ref().is_none_or(|b| b.3 < f.score) { best = Some((id, c, f.free, f.score)) } }
    } } }
    best
}

/// "2026.12.9" < "2026.12.10"
pub fn newer(latest: &str, here: &str) -> bool {
    let n = |s: &str| -> Vec<u64> { s.trim_start_matches('v').split(['.', '-']).map_while(|p| p.parse().ok()).collect() };
    !n(latest).is_empty() && n(latest) > n(here)
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Release { pub version: String, pub url: String }
/// The newest release and its Android file, from GitHub's answer. A repository can carry more than one app: the file is named after the repository.
pub fn release(repo: &str, json: &Value) -> Option<Release> {
    let version = json["tag_name"].as_str()?.trim_start_matches('v').to_string();
    let url = json["assets"].as_array()?.iter().find_map(|a| {
        let name = a["name"].as_str()?;
        let rest = name.strip_prefix(repo)?.strip_prefix('-')?;
        (name.ends_with(".apk") && rest.starts_with(|c: char| c.is_ascii_digit())).then(|| a["browser_download_url"].as_str()).flatten()
    })?;
    url.starts_with(&format!("https://github.com/TurboNZL/{repo}/releases/download/")).then(|| Release { version, url: url.into() })
}

/// The app somebody means by a name: exact, then the start of it, then any of its words.
pub fn named<'a>(names: &'a [(String, String)], said: &str) -> Option<&'a (String, String)> {
    let said = words(said).concat();
    if said.is_empty() { return None }
    let plain: Vec<(String, &(String, String))> = names.iter().map(|n| (words(&n.0).concat(), n)).collect();
    plain.iter().find(|(p, _)| *p == said).or_else(|| plain.iter().filter(|(p, _)| p.starts_with(&said)).min_by_key(|(p, _)| p.len()))
        .or_else(|| plain.iter().filter(|(p, _)| said.len() > 2 && p.contains(&said)).min_by_key(|(p, _)| p.len())).map(|(_, n)| *n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test] fn versions() { assert!(newer("v2026.12.10", "2026.12.9") && !newer("2026.12.9", "2026.12.9") && !newer("latest", "1") && newer("2027.1.0", "2026.12.200")) }
    #[test] fn picks_the_phone_app() {
        let base = "https://github.com/TurboNZL/turbomusic/releases/download/v1/";
        let j = json!({"tag_name":"v2026.12.166","assets":[{"name":"turbomusic-server-2026.12.166.apk","browser_download_url":format!("{base}s.apk")},{"name":"turbomusic-2026.12.166.apk","browser_download_url":format!("{base}m.apk")}]});
        assert_eq!(release("turbomusic", &j).unwrap(), Release { version: "2026.12.166".into(), url: format!("{base}m.apk") });
        assert!(release("turbomusic", &json!({"tag_name":"v1","assets":[{"name":"turbomusic-1.apk","browser_download_url":"https://evil.example/x.apk"}]})).is_none());
    }
    #[test] fn finds_an_app_by_name() {
        let all: Vec<(String, String)> = [("HERE WeGo", "a"), ("Google Maps", "b"), ("Messages", "c"), ("Phone", "d")].map(|(a, b)| (a.into(), b.into())).to_vec();
        for (s, id) in [("maps", "b"), ("here we go", "a"), ("messages", "c"), ("phone", "d")] { assert_eq!(named(&all, s).unwrap().1, id) }
        assert!(named(&all, "spotify").is_none());
    }
}
