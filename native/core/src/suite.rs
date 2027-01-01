//! The TurboSuite apps: which there are, what each one offers, and what the user allowed. Nothing is connected until the user says so.
use crate::sentence::{Sentence, words};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub struct Known { pub id: &'static str, pub name: &'static str, pub packages: &'static [&'static str], pub repo: &'static str, pub about: &'static str }

/// The library: what each app is, and where else it runs.
pub struct Page { pub id: &'static str, pub name: &'static str, pub repo: &'static str, pub about: &'static str, pub more: &'static str, pub on: &'static str }
pub const LIBRARY: &[Page] = &[
    Page { id: "music", name: "TurboMusic", repo: "turbomusic", about: "Your music library", on: "Android, Windows, Linux and the web",
        more: "A library of the music you own. It ranks your songs by asking which of two you like better, plays by rules you set, and works offline." },
    Page { id: "keep", name: "TurboKeep", repo: "turbokeep", about: "Notes and tasks", on: "Android and the web, with your own TurboKeep server",
        more: "To-dos and notes in one list, with tags. It imports from Standard Notes and Vikunja, and exports so you can leave at any time." },
    Page { id: "pantry", name: "TurboPantry", repo: "turbopantry", about: "Shopping lists and recipes", on: "Android and the web, with your own TurboPantry server",
        more: "Recipes, what is in the pantry, and a shopping list the whole house shares." },
    Page { id: "viewer", name: "TurboViewer", repo: "turboviewer", about: "Videos, with your own statistics", on: "Android, and Chromium browsers on a computer",
        more: "Keeps your YouTube history and statistics on your own device, with no account. The Android app also blocks ads." },
    Page { id: "cut", name: "TurboCut", repo: "turbocut", about: "Video editor", on: "Android, Windows, Linux and the web",
        more: "A multi-track video editor for short clips and longer ones, with automatic captions made on your device." },
    Page { id: "box", name: "TurboBox", repo: "turbobox", about: "Your web pages in one place", on: "Android",
        more: "Keeps web pages running in the background: pin a video or a web app, open it with one tap, run several at once." },
    Page { id: "docs", name: "TurboDocs", repo: "turbodocs", about: "Documents, sheets and slides", on: "Windows and Linux",
        more: "Opens, edits and saves documents, spreadsheets and presentations in one themed desktop app." },
    Page { id: "budget", name: "TurboBudget", repo: "turbobudget", about: "Personal budgeting", on: "The web",
        more: "Accounts, subscriptions, debts, taxes and graphs. It runs in the browser and your data never leaves your device." },
    Page { id: "chat", name: "TurboChat", repo: "turbochat", about: "Group messenger", on: "The web, with a server on Linux",
        more: "A small, fast group messenger that you host yourself." },
    Page { id: "config", name: "TurboConfig Loader", repo: "turboconfig-loader", about: "Streaming setups for OBS", on: "Windows, macOS and Linux",
        more: "Puts a whole OBS Studio setup, scenes, profiles and plugins list, into any install from one file." },
    Page { id: "mc", name: "TurboMC Server", repo: "turbomc-server", about: "Minecraft servers", on: "Linux, Windows and macOS (early, build it yourself)",
        more: "Keeps your Minecraft servers in one list: pick a version, add mods or plugins and start it with a live console." },
];
pub fn library(id: &str) -> Option<&'static Page> { LIBRARY.iter().find(|p| p.id == id) }
/// Where to read about an app and get it for a computer: its releases, or the project itself while it has none.
pub fn web(p: &Page) -> String {
    let releases = !matches!(p.id, "budget" | "mc");
    format!("https://github.com/TurboNZL/{}{}", p.repo, if releases { "/releases/latest" } else { "" })
}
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
/// TurboDroid Auto, the car-only app that goes with this one. Released beside it, under the same version.
pub const CAR: &str = "car";
pub const CAR_PACKAGE: &str = "turbonzl.turbodroidauto.car";
/// What the computer's package is called in a release.
pub const DESKTOP_FILE: &str = "turbosuite-desktop";
pub const CAR_FILE: &str = "turbodroid-auto";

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
pub struct Release { pub version: String, pub url: String, /** the file's size and SHA-256 as GitHub has them: what an update made from the installed app is checked against */ pub size: u64, pub sha256: String }
/// The newest release and its Android file, from GitHub's answer. A repository can carry more than one app: the file is named after the app,
/// which is mostly the repository's name.
/// `end`: what kind of file, ".apk" for the phone and ".deb" for a computer.
pub fn release(repo: &str, file: &str, end: &str, json: &Value) -> Option<Release> {
    let version = json["tag_name"].as_str()?.trim_start_matches('v').to_string();
    let asset = json["assets"].as_array()?.iter().find(|a| {
        let name = a["name"].as_str().unwrap_or("");
        name.strip_prefix(file).and_then(|r| r.strip_prefix('-')).is_some_and(|rest| name.ends_with(end) && rest.starts_with(|c: char| c.is_ascii_digit()))
    })?;
    let url = asset["browser_download_url"].as_str()?;
    url.starts_with(&format!("https://github.com/TurboNZL/{repo}/releases/download/")).then(|| Release { version, url: url.into(), size: asset["size"].as_u64().unwrap_or(0), sha256: asset["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).unwrap_or("").into() })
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
        assert_eq!(release("turbomusic", "turbomusic", ".apk", &j).unwrap(), Release { version: "2026.12.166".into(), url: format!("{base}m.apk"), size: 0, sha256: "".into() });
        assert!(release("turbomusic", "turbomusic", ".apk", &json!({"tag_name":"v1","assets":[{"name":"turbomusic-1.apk","browser_download_url":"https://evil.example/x.apk"}]})).is_none());
    }
    #[test] fn the_two_apps_of_one_release() {
        let base = "https://github.com/TurboNZL/turbosuite-app/releases/download/v1/";
        let j = json!({"tag_name":"v1","assets":[{"name":"turbodroid-auto-1-android.apk","browser_download_url":format!("{base}c.apk")},{"name":"turbosuite-app-1-android.apk","browser_download_url":format!("{base}s.apk")}]});
        assert_eq!(release(SELF_REPO, SELF_REPO, ".apk", &j).unwrap().url, format!("{base}s.apk"));
        assert_eq!(release(SELF_REPO, CAR_FILE, ".apk", &j).unwrap().url, format!("{base}c.apk"));
    }
    #[test] fn every_phone_app_is_in_the_library() {
        for k in KNOWN { let p = library(k.id).expect(k.id); assert_eq!((p.name, p.repo, p.about), (k.name, k.repo, k.about)) }
    }
    #[test] fn finds_an_app_by_name() {
        let all: Vec<(String, String)> = [("HERE WeGo", "a"), ("Google Maps", "b"), ("Messages", "c"), ("Phone", "d")].map(|(a, b)| (a.into(), b.into())).to_vec();
        for (s, id) in [("maps", "b"), ("here we go", "a"), ("messages", "c"), ("phone", "d")] { assert_eq!(named(&all, s).unwrap().1, id) }
        assert!(named(&all, "spotify").is_none());
    }
}
