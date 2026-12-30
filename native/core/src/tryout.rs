//! Try-outs: test builds the suite's apps publish on TurboNZL/turboui, each described by its release's `tryout.json` (docs/TRYOUTS.md).
use serde::{Deserialize, Serialize};
use serde_json::Value;

const FROM: &str = "https://github.com/TurboNZL/turboui/releases/download/";

/// Only an app of the suite may come out of this, whatever a file says it is.
pub fn ours(package: &str) -> bool { ["turbonzl.", "app.turbo", "nz.turbo.", "com.turbonzl."].iter().any(|p| package.starts_with(p)) }

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Tryout { pub name: String, pub title: String, pub notes: String, pub package: String, #[serde(rename = "versionCode")] pub code: u64, pub version: String, pub cert: String, pub apk: String, #[serde(default)] pub url: String }

fn asset<'a>(release: &'a Value, name: &str) -> Option<&'a str> {
    release["assets"].as_array()?.iter().find(|a| a["name"] == name).and_then(|a| a["browser_download_url"].as_str()).filter(|u| u.starts_with(FROM))
}

/// The releases, as GitHub lists them (newest first), that describe themselves.
pub fn described(releases: &Value) -> Vec<(&Value, &str)> {
    releases.as_array().into_iter().flatten().filter(|r| r["draft"] != true).filter_map(|r| Some((r, asset(r, "tryout.json")?))).collect()
}

/// One release with what its `tryout.json` says. None when the file it names is not there or it is not an app of the suite.
pub fn read(release: &Value, file: &str) -> Option<Tryout> {
    let mut t: Tryout = serde_json::from_str(file).ok()?;
    t.url = asset(release, &t.apk).filter(|_| t.apk.ends_with(".apk"))?.into();
    t.cert = t.cert.to_ascii_lowercase();
    let short = |s: &str, n| s.chars().take(n).collect::<String>();
    (t.name, t.title, t.notes) = (short(&t.name, 40), short(&t.title, 60), short(&t.notes, 300));
    (ours(&t.package) && t.cert.len() == 64 && !t.name.is_empty()).then_some(t)
}

/// How a build stands to what is on the phone: `here` is the installed app's version code and certificate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fits { New, Over, Same, OtherKey, Older }

pub fn fits(code: u64, cert: &str, here: Option<(u64, &str)>) -> Fits {
    match here {
        None => Fits::New,
        Some((_, c)) if !c.eq_ignore_ascii_case(cert) => Fits::OtherKey,
        Some((n, _)) if code < n => Fits::Older,
        Some((n, _)) if code == n => Fits::Same,
        Some(_) => Fits::Over,
    }
}

impl Fits {
    pub fn can(self) -> bool { !matches!(self, Fits::OtherKey | Fits::Older) }
    pub fn short(self) -> &'static str { match self { Fits::New => "Installs as a new app", Fits::Over => "Updates what you have", Fits::Same => "You have this one", Fits::OtherKey => "Cannot install over yours", Fits::Older => "Older than yours" } }
    pub fn long(self) -> &'static str {
        match self {
            Fits::New => "It installs as a new app, beside anything you have.",
            Fits::Over => "It installs over the app you have under the same name to Android, and keeps what is in it.",
            Fits::Same => "You have this one. Installing it again keeps what is in it.",
            Fits::OtherKey => "It cannot be installed over the app you have: it is signed with another key. Removing that app first would lose what is in it.",
            Fits::Older => "It is older than the app you have, so Android will not take it.",
        }
    }
}
