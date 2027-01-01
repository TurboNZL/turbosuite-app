//! Puts the pieces together. It keeps what the user chose (one file), what the phone reported, and the conversation, and answers questions about them.
use crate::fixes::{self, Fix};
use crate::gemini::{self, Answer, Talk, Tool};
use crate::number;
use crate::pack::Pack;
use crate::screens;
use crate::sentence::{Sentence, words};
use crate::suite::{self, Allowed, Here, Release};
use crate::tryout::{self, Tryout};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Home { pub text: String, pub label: String, pub lat: f64, pub lon: f64 }

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    pub welcomed: bool,
    pub style: String, pub palette: String, pub follow: bool,
    pub language: String, /** "", "good" or "best" */ pub better: String,
    pub fixes: Vec<Fix>,
    pub wake: bool, pub duck: bool, /** answers to what was typed are read aloud too */ pub speak_typed: bool, pub gain: f64,
    pub gemini_key: String, pub gemini_apps: bool,
    pub home: Option<Home>,
    pub car_mark: bool,
    /// how TurboMusic and TurboSuite share the car: "off", "inside" (our talk button on TurboMusic's screen) or "instead" (TurboMusic shows here only)
    pub pairing: String,
    pub apps: BTreeMap<String, Allowed>,
    /// when each one ends, in seconds since 1970
    pub timers: Vec<u64>,
}
impl Default for Settings {
    fn default() -> Self { Settings { welcomed: false, style: "liquid".into(), palette: "red".into(), follow: true, language: "en".into(), better: "good".into(), fixes: vec![], wake: true, duck: true, speak_typed: false, gain: 1.0, gemini_key: String::new(), gemini_apps: true, home: None, car_mark: true, pairing: "off".into(), apps: BTreeMap::new(), timers: vec![] } }
}

/// One thing said and what came of it.
#[derive(Serialize, Clone, Debug)]
pub struct Line { pub id: u64, pub you: String, /** as it was heard, before anything was put right; empty when it was typed */ pub heard: String, pub answer: String, /** "phone", "gemini" or an app's id */ pub by: String, pub name: String, pub car: bool, pub busy: bool }

/// A question that waits for the app around the core to report back.
struct Open { question: String, model: usize, tried: u32, plain: bool, /** Gemini's own turn, when it asked for the command */ call: Option<Value>, app: String, private: bool, then: String }

/// What a sentence asks for: an app, its command, the words that go with it and whether it is private; or something the phone does itself.
enum Meant { App(String, String, BTreeMap<String, String>, bool), Own(String, BTreeMap<String, String>) }

pub struct Core {
    dir: PathBuf,
    pub set: Settings,
    pub pack: Pack,
    /// the suite's apps on this phone, in the order of the catalogue
    pub here: Vec<(String, Here)>,
    pub releases: BTreeMap<String, Release>,
    /// the newest try-out of each app id, newest first
    pub tryouts: Vec<Tryout>,
    /// what the phone last said about itself: permissions, speech models, downloads
    pub facts: Value,
    pub index: Value,
    names: Vec<(String, String)>,
    shared: HashMap<String, String>,
    lines: Vec<Line>,
    open: HashMap<u64, Open>,
    talk: Talk,
    next: u64,
}

impl Core {
    pub fn open(dir: &Path) -> Core {
        let set: Settings = std::fs::read_to_string(dir.join("settings.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let mut c = Core { dir: dir.into(), set, pack: Pack::english(), here: vec![], releases: BTreeMap::new(), tryouts: vec![], facts: json!({}), index: serde_json::from_str(include_str!("../../../packs/index.json")).unwrap(), names: vec![], shared: HashMap::new(), lines: vec![], open: HashMap::new(), talk: Talk::default(), next: 1 };
        c.load_pack();
        c
    }
    fn load_pack(&mut self) {
        self.pack = if self.set.language == "en" { Pack::english() } else {
            match std::fs::read_to_string(self.pack_file(&self.set.language)).map_err(|e| e.to_string()).and_then(|s| Pack::read(&s)) { Ok(p) => p, Err(_) => { self.set.language = "en".into(); Pack::english() } }
        }
    }
    fn pack_file(&self, code: &str) -> PathBuf { self.dir.join(format!("pack-{}.json", code.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>())) }
    pub fn has_pack(&self, code: &str) -> bool { code == "en" || self.pack_file(code).exists() }
    /// Written beside the old file and then swapped, so a phone that goes off half way keeps the old one.
    fn save(&self) -> Result<(), String> {
        let (new, old) = (self.dir.join("settings.new"), self.dir.join("settings.json"));
        std::fs::write(&new, serde_json::to_vec_pretty(&self.set).unwrap()).and_then(|_| std::fs::rename(new, old)).map_err(|e| e.to_string())
    }
    pub fn allowed(&self, id: &str) -> Allowed { self.set.apps.get(id).cloned().unwrap_or_default() }
    /// The newer version of an app that is here, when there is one. `suite` is this app itself.
    pub fn update(&self, id: &str) -> Option<&Release> {
        let here = if id == suite::SELF { self.facts["version"].as_str()? } else if id == suite::CAR { self.facts["car_version"].as_str()? } else { &self.here.iter().find(|(i, _)| i == id)?.1.version };
        self.releases.get(id).filter(|r| suite::newer(&r.version, here))
    }
    pub fn better(&self) -> Option<&crate::pack::Model> { self.pack.better.iter().find(|b| b.id == self.set.better) }
    fn connected(&self) -> Vec<(String, Here)> { self.here.iter().filter(|(id, _)| self.allowed(id).connected).cloned().collect() }
    pub fn name(&self, id: &str) -> String { suite::known(id).map(|k| k.name.to_string()).or_else(|| self.here.iter().find(|(i, _)| i == id).map(|(_, h)| h.name.clone())).unwrap_or_else(|| id.into()) }

    pub fn ask(&mut self, op: &str, q: &Value) -> Value {
        let text = |k: &str| q[k].as_str().unwrap_or("").to_string();
        match op {
            "state" => self.state(),
            "screen" => screens::screen(self, &text("id")),
            "chat" => json!(self.lines),
            "clear" => { self.lines.clear(); self.talk.clear(); json!({}) }
            "facts" => { if let (Some(f), Some(n)) = (self.facts.as_object_mut(), q.as_object()) { for (k, v) in n { f.insert(k.clone(), v.clone()); } } json!({}) }
            "import" => self.import(q),
            "set" => self.put(&text("id"), &q["value"]),
            "apps" => { self.phone_has(q); json!({}) }
            "installed" => { self.names = q["names"].as_array().into_iter().flatten().filter_map(|n| Some((n[0].as_str()?.into(), n[1].as_str()?.into()))).collect(); json!({}) }
            "shared" => { let t = text("text"); if t.is_empty() { self.shared.remove(&text("app")); } else { self.shared.insert(text("app"), t.chars().take(40_000).collect()); } json!({}) }
            "release" => {
                let id = text("id");
                let repo = if id == suite::SELF || id == suite::CAR { suite::SELF_REPO } else { suite::known(&id).map_or("", |k| k.repo) };
                let (file, end) = match (id.as_str(), self.facts["desktop"] == true) { (suite::CAR, _) => (suite::CAR_FILE, ".apk"), (suite::SELF, true) => (suite::DESKTOP_FILE, ".deb"), _ => (repo, ".apk") };
                match suite::release(repo, file, end, &q["json"]) { Some(r) => { let mut v = json!(r); v["package"] = json!(self.here.iter().find(|(i, _)| *i == id).map(|(_, h)| &h.package)); self.releases.insert(id, r); v } None => json!({ "error": "no file for this device in the newest release" }) }
            }
            // the list of releases in, the descriptions to fetch out
            "tryouts" => { self.tryouts.clear(); json!(tryout::described(&q["json"]).into_iter().map(|(r, url)| json!({ "release": r, "file": url })).collect::<Vec<_>>()) }
            "tryout" => {
                if let Some(t) = tryout::read(&q["release"], &text("file")) { if self.tryouts.iter().all(|o| o.package != t.package) { self.tryouts.push(t) } }
                json!({})
            }
            "tryout_apk" => self.tryouts.iter().find(|t| t.package == text("package")).map_or(json!({ "error": "that try-out is gone" }), |t| json!(t)),
            "tryout_packages" => json!(self.tryouts.iter().map(|t| &t.package).collect::<Vec<_>>()),
            // the downloaded file itself, which has the last word over what was said about it
            "tryout_file" => {
                let here = q["here_code"].as_u64().map(|n| (n, q["here_cert"].as_str().unwrap_or("")));
                let fits = tryout::fits(q["code"].as_u64().unwrap_or(0), &text("cert"), here);
                if text("package") != text("wanted") || !tryout::ours(&text("package")) { json!({ "error": "The file is not what it should be" }) } else if fits.can() { json!({}) } else { json!({ "error": fits.long() }) }
            }
            "repos" => json!(suite::KNOWN.iter().map(|k| (k.id, k.repo)).chain([(suite::SELF, suite::SELF_REPO), (suite::CAR, suite::SELF_REPO)]).map(|(id, r)| json!({ "id": id, "repo": r })).collect::<Vec<_>>()),
            "packages" => json!(suite::KNOWN.iter().flat_map(|k| k.packages).collect::<Vec<_>>()),
            "pack" => match Pack::read(&text("json")) {
                Ok(p) if p.code == text("code") => match std::fs::write(self.pack_file(&p.code), text("json")) { Ok(_) => json!({ "speech": p.speech.url }), Err(e) => json!({ "error": e.to_string() }) },
                Ok(_) => json!({ "error": "this is another language" }), Err(e) => json!({ "error": e }),
            },
            "heard" => self.heard(q),
            "fix" => {
                let Some(l) = self.lines.iter().find(|l| q["id"] == l.id) else { return json!({ "error": "that sentence is gone" }) };
                if let Some(f) = fixes::learn(if l.heard.is_empty() { &l.you } else { &l.heard }, &text("text")) { fixes::add(&mut self.set.fixes, f.clone()); let _ = self.save(); json!(f) } else { json!({}) }
            }
            "gemini" => self.gemini(q),
            "ran" => self.ran(q),
            "timer_done" => { let now = q["now"].as_u64().unwrap_or(0); let n = self.set.timers.len(); self.set.timers.retain(|t| *t > now + 1); let _ = self.save(); if self.set.timers.len() < n { let s = self.pack.say("timer_done", &[]); self.note(&s); json!({ "say": s }) } else { json!({}) } }
            _ => json!({ "error": format!("no such question: {op}") }),
        }
    }

    /// The pairing in force: what was chosen, while TurboMusic is connected and is a version that knows about pairing. "instead" also needs
    /// TurboDroid Auto: without it TurboMusic would leave the car with nowhere else to play.
    pub fn pairing(&self) -> &str {
        let on = self.allowed("music").connected && self.facts["music_pairs"] == true && (self.set.pairing != "instead" || self.facts["car_version"].is_string());
        if on { &self.set.pairing } else { "off" }
    }

    fn state(&self) -> Value {
        let s = &self.set;
        let better = self.better();
        let mut wake = vec![self.pack.wake.phrase.clone()];
        wake.extend(self.pack.wake.decoys.iter().cloned());
        wake.push("[unk]".into());
        json!({ "welcomed": s.welcomed, "style": s.style, "palette": s.palette, "follow": s.follow, "language": s.language, "locale": self.pack.locale, "wake": s.wake, "duck": s.duck, "speak_typed": s.speak_typed, "updates": self.here.iter().filter(|(id, _)| self.update(id).is_some()).count(), "own_update": self.update(suite::SELF).is_some(), "gain": s.gain, "car_mark": s.car_mark, "pairing": self.pairing(), "timers": s.timers,
            "speech": self.pack.speech.url, "better": better.map_or("", |b| &b.url), "better_sha256": better.map_or("", |b| &b.sha256), "wake_phrase": self.pack.wake.phrase, "wake_words": wake, "gemini": !s.gemini_key.is_empty(),
            "share": self.here.iter().filter(|(id, _)| { let a = self.allowed(id); a.connected && a.share }).map(|(id, h)| json!({ "id": id, "package": h.package })).collect::<Vec<_>>(),
            "music": self.connected().iter().find(|(id, _)| id == "music").map(|(_, h)| h.package.clone()) })
    }

    /// From the app this one replaces, once: only while nothing has been chosen here.
    fn import(&mut self, q: &Value) -> Value {
        if self.dir.join("settings.json").exists() { return json!({ "done": false }) }
        if let Some(k) = q["gemini_key"].as_str() { self.set.gemini_key = k.trim().into() }
        if let Ok(h) = serde_json::from_value::<Home>(q["home"].clone()) { self.set.home = Some(h) }
        if let Some(g) = q["gain"].as_f64() { self.set.gain = g.clamp(1.0, 8.0) }
        match self.save() { Ok(_) => json!({ "done": true }), Err(e) => json!({ "error": e }) }
    }

    fn put(&mut self, id: &str, v: &Value) -> Value {
        let (b, t) = (v.as_bool(), v.as_str().map(|s| s.trim().to_string()));
        let s = &mut self.set;
        let app = |s: &mut Settings, id: &str, f: &dyn Fn(&mut Allowed)| f(s.apps.entry(id.into()).or_default());
        match (id, b, t) {
            ("welcomed", Some(b), _) => s.welcomed = b,
            ("follow", Some(b), _) => s.follow = b, ("wake", Some(b), _) => s.wake = b, ("duck", Some(b), _) => s.duck = b, ("speak_typed", Some(b), _) => s.speak_typed = b,
            ("gemini_apps", Some(b), _) => s.gemini_apps = b, ("car_mark", Some(b), _) => s.car_mark = b,
            ("style", _, Some(t)) => s.style = t, ("palette", _, Some(t)) => s.palette = t,
            ("gemini_key", _, Some(t)) => s.gemini_key = t, ("better", _, Some(t)) => s.better = t,
            ("language", _, Some(t)) => { if !self.has_pack(&t) { return json!({ "error": "not downloaded" }) } self.set.language = t; self.load_pack(); self.talk.clear() }
            ("gain", ..) if v.is_number() => s.gain = v.as_f64().unwrap_or(1.0).clamp(1.0, 8.0),
            (x, ..) if x.starts_with("unlearn:") => { let i = x[8..].parse::<usize>().unwrap_or(usize::MAX); if i < s.fixes.len() { s.fixes.remove(i); } }
            ("home", _, Some(t)) if t.is_empty() => s.home = None,
            ("home", ..) if v.is_object() => match serde_json::from_value(v.clone()) { Ok(h) => s.home = Some(h), Err(e) => return json!({ "error": e.to_string() }) },
            // one or the other: choosing one drops the other
            (x @ ("pair:inside" | "pair:instead"), Some(b), _) => { let mode = &x[5..]; if b { s.pairing = mode.into() } else if s.pairing == mode { s.pairing = "off".into() } }
            (x, Some(b), _) if x.starts_with("connect:") => { let id = &x[8..]; app(s, id, &|a| { a.connected = b; if !b { a.share = false } }); if !b && id == "music" { s.pairing = "off".into() } if !b { self.shared.remove(id); self.talk.clear() } }
            (x, Some(b), _) if x.starts_with("share:") => { let id = &x[6..]; app(s, id, &|a| a.share = b); if !b { self.shared.remove(id); self.talk.clear() } }
            _ => return json!({ "error": format!("cannot set {id}") }),
        }
        match self.save() { Ok(_) => json!({}), Err(e) => json!({ "error": e }) }
    }

    fn phone_has(&mut self, q: &Value) {
        let mut found: Vec<(String, Here)> = vec![];
        for a in q["apps"].as_array().into_iter().flatten() {
            let package = a["package"].as_str().unwrap_or("").to_string();
            let k = suite::KNOWN.iter().find(|k| k.packages.contains(&package.as_str()));
            let d = &a["describe"];
            let here = Here { version: a["version"].as_str().unwrap_or("").into(), name: k.map(|k| k.name.to_string()).unwrap_or_else(|| d["name"].as_str().unwrap_or(&package).chars().take(40).collect()), commands: suite::commands(d), package };
            let id = k.map_or(here.package.clone(), |k| k.id.into());
            // two editions of one app: the one that takes commands, else the first in the catalogue
            match found.iter_mut().find(|(i, _)| *i == id) { Some((_, old)) => if old.commands.is_empty() && !here.commands.is_empty() { *old = here }, None => found.push((id, here)) }
        }
        found.sort_by_key(|(id, h)| (suite::KNOWN.iter().position(|k| k.id == id).unwrap_or(99), h.name.clone()));
        self.here = found;
    }

    // ---- talking

    fn line(&mut self, id: u64) -> &mut Line { let at = self.lines.iter().position(|l| l.id == id).unwrap_or(self.lines.len() - 1); &mut self.lines[at] }
    fn start(&mut self, you: &str, car: bool) -> u64 {
        let id = self.next; self.next += 1;
        self.lines.push(Line { id, you: you.into(), heard: String::new(), answer: String::new(), by: "phone".into(), name: String::new(), car, busy: true });
        if self.lines.len() > 200 { let l = self.lines.remove(0); self.open.remove(&l.id); }
        id
    }
    fn note(&mut self, said: &str) { let id = self.start("", false); self.finish(id, "phone", said.into()); }
    /// The last word on a question: it goes into the conversation and is read aloud.
    fn finish(&mut self, id: u64, by: &str, say: String) -> Value {
        self.open.remove(&id);
        let name = if by == "phone" || by == "gemini" { String::new() } else { self.name(by) };
        let l = self.line(id);
        l.answer = say.clone(); l.by = by.into(); l.name = name; l.busy = false;
        json!({ "id": id, "do": "say", "say": say })
    }

    fn heard(&mut self, q: &Value) -> Value {
        let (mut heard, now) = (q["text"].as_str().unwrap_or("").trim().to_string(), q["now"].as_u64().unwrap_or(0));
        let (spoken, woke) = (q["spoken"] == true, q["woke"] == true);
        let phrase = self.pack.wake.phrase.clone();
        if woke { heard = fixes::unwake(&heard, &phrase) }
        let text = if spoken { fixes::apply(&self.set.fixes, &heard) } else { heard.clone() };
        // what else it could have been: the other model's reading, and each without its first word, which can be what is left of the wake word
        let mut readings = vec![text.clone()];
        if spoken {
            if let Some(t) = q["also"].as_str() { let t = if woke { fixes::unwake(t, &phrase) } else { t.into() }; readings.push(fixes::apply(&self.set.fixes, &t)) }
            if woke { let less: Vec<String> = readings.iter().filter_map(|r| r.split_once(' ').map(|(_, rest)| rest.to_string())).collect(); readings.extend(less) }
        }
        if words(&text).is_empty() { return json!({ "do": "nothing" }) }
        let id = self.start(&text, q["car"] == true && self.set.car_mark);
        if spoken { self.line(id).heard = heard }
        let apps = self.connected();
        for t in readings {
            let Some(m) = self.command(&apps, &words(&t)) else { continue };
            if t != text { self.line(id).you = t.clone() }
            return match m {
                Meant::App(app, command, free, private) => self.run(id, app, command, json!(free), private, None, &t),
                Meant::Own(c, free) => self.own(id, &c, free, q, now),
            }
        }
        if !self.set.gemini_key.is_empty() {
            self.open.insert(id, Open { question: text, model: 0, tried: 1, plain: false, call: None, app: String::new(), private: false, then: String::new() });
            self.line(id).by = "gemini".into();
            return self.send(id, now, 0)
        }
        let s = self.pack.say("unknown", &[]);
        self.finish(id, "phone", s)
    }

    /// The surest command: an app's, or one of the phone's own. On a tie the app's.
    fn command(&self, apps: &[(String, Here)], said: &[String]) -> Option<Meant> {
        let theirs = suite::best(apps, said);
        let mut own: Option<(&str, BTreeMap<String, String>, i32)> = None;
        for (c, all) in &self.pack.commands { for s in all.iter().filter_map(|s| Sentence::read(s)) { if let Some(f) = s.find(said) {
            // "set a timer for ..." only counts when a length of time follows; "open the pod bay doors" only when there is such an app
            let fits = match c.as_str() {
                "timer_set" => f.free.get("length").is_some_and(|l| number::duration(&words(l), &self.pack).is_some()) || f.score >= 15,
                "open" => f.free.get("app").is_some_and(|a| suite::named(&self.names, a).is_some()),
                _ => true,
            };
            if fits && own.as_ref().is_none_or(|o| o.2 < f.score) { own = Some((c, f.free, f.score)) }
        } } }
        match (theirs, own) {
            (Some((app, c, free, score)), own) if own.as_ref().is_none_or(|o| o.2 <= score) => Some(Meant::App(app.into(), c.id.clone(), free, c.private)),
            (_, own) => own.map(|(c, free, _)| Meant::Own(c.into(), free)),
        }
    }

    fn own(&mut self, id: u64, command: &str, free: BTreeMap<String, String>, q: &Value, now: u64) -> Value {
        let clock = |k: &str| q[k].as_str().unwrap_or("").to_string();
        let say = |s: &Core, id: &str, f: &[(&str, &str)]| s.pack.say(id, f);
        let t = match command {
            "time" => say(self, "time", &[("time", &clock("time"))]),
            "date" => say(self, "date", &[("date", &clock("date"))]),
            "timer_set" => match free.get("length").and_then(|l| number::duration(&words(l), &self.pack)) {
                Some(n) => { self.set.timers.push(now + n); self.set.timers.sort(); let _ = self.save(); say(self, "timer_set", &[("length", &self.pack.length(n))]) }
                None => say(self, "timer_unclear", &[]),
            },
            "timer_cancel" => { let any = !self.set.timers.is_empty(); self.set.timers.clear(); let _ = self.save(); say(self, if any { "timer_cancelled" } else { "timer_none" }, &[]) }
            "timer_left" => match self.set.timers.iter().find(|t| **t > now) { Some(t) => say(self, "timer_left", &[("length", &self.pack.length(t - now))]), None => say(self, "timer_none", &[]) },
            "stop" => { self.open.remove(&id); self.lines.pop(); return json!({ "do": "stop" }) }
            "torch_on" | "torch_off" => return self.act(id, json!({ "do": "torch", "on": command == "torch_on" }), say(self, command, &[])),
            "open" => match suite::named(&self.names, &free["app"]).cloned() { Some((name, package)) => return self.act(id, json!({ "do": "open", "package": package }), say(self, "opening", &[("app", &name)])), None => say(self, "not_installed", &[("app", &free["app"])]) },
            "home" => match self.set.home.clone() { Some(h) => return self.act(id, json!({ "do": "navigate", "lat": h.lat, "lon": h.lon, "place": h.label }), say(self, "navigating", &[("place", &h.text)])), None => say(self, "no_home", &[]) },
            "navigate" => { let p = free["place"].clone(); return self.act(id, json!({ "do": "navigate", "place": p }), say(self, "navigating", &[("place", &p)])) }
            _ => say(self, "unknown", &[]),
        };
        self.finish(id, "phone", t)
    }
    /// Something the phone has to do first; `then` is said when it worked.
    fn act(&mut self, id: u64, mut what: Value, then: String) -> Value {
        self.open.insert(id, Open { question: String::new(), model: 0, tried: 0, plain: false, call: None, app: String::new(), private: false, then });
        what["id"] = json!(id);
        what
    }

    #[allow(clippy::too_many_arguments)]
    fn run(&mut self, id: u64, app: String, command: String, free: Value, private: bool, call: Option<Value>, question: &str) -> Value {
        let Some(package) = self.here.iter().find(|(i, _)| *i == app).map(|(_, h)| h.package.clone()) else { return self.finish(id, "phone", String::new()) };
        let name = self.name(&app);
        let l = self.line(id); l.by = app.clone(); l.name = name;
        // with free words in it ("play …") the sentence can have meant something else: remembered in `then`, see `ran`
        let loose = free.as_object().is_some_and(|f| !f.is_empty());
        self.open.insert(id, Open { question: question.into(), model: 0, tried: 0, plain: false, call, app, private, then: if loose { "loose".into() } else { String::new() } });
        json!({ "id": id, "do": "run", "package": package, "command": command, "captures": free, "language": self.pack.code })
    }

    /// What came of a `run`, `open`, `navigate` or `torch`. `say`: the app's own words; none when it did not answer.
    fn ran(&mut self, q: &Value) -> Value {
        let (id, ok, now) = (q["id"].as_u64().unwrap_or(0), q["ok"] == true, q["now"].as_u64().unwrap_or(0));
        let Some(o) = self.open.remove(&id) else { return json!({ "do": "nothing" }) };
        if o.app.is_empty() {
            let place = q["place"].as_str().unwrap_or("");
            let t = if ok { o.then } else if !place.is_empty() { self.pack.say("no_place", &[("place", place)]) } else { q["say"].as_str().map(str::to_string).unwrap_or_else(|| self.pack.say("failed", &[])) };
            return self.finish(id, "phone", t)
        }
        let theirs = q["say"].as_str();
        let t = match theirs { None => self.pack.say("no_answer", &[("app", &self.name(&o.app))]), Some("") => self.pack.say(if ok { "done" } else { "failed" }, &[]), Some(s) => s.chars().take(2000).collect() };
        // not when the app asks something back, or says that this was its last word on it
        let last = q["final"] == true || theirs.is_some_and(|s| s.trim_end().ends_with('?'));
        if !ok && !last && theirs.is_some() && o.call.is_none() && !o.private && !o.then.is_empty() && !self.set.gemini_key.is_empty() && self.set.gemini_apps {
            self.open.insert(id, Open { question: o.question, model: 0, tried: 1, plain: false, call: None, app: String::new(), private: false, then: t });
            let l = self.line(id); l.by = "gemini".into(); l.name.clear();
            return self.send(id, now, 0)
        }
        if let (Some(call), false) = (o.call, o.private) {
            // the app's own words only go to Gemini when the user shares that app
            let outcome = match theirs { None => "the app did not answer", Some(s) if !s.is_empty() && self.allowed(&o.app).share => s, _ if ok => "done", _ => "it did not work" };
            let mut turns = vec![gemini::turn("user", json!({ "text": o.question })), call];
            turns.extend(gemini::result(outcome));
            self.talk.add(now, turns);
        }
        self.finish(id, &o.app, t)
    }

    fn send(&mut self, id: u64, now: u64, wait: u32) -> Value {
        let o = &self.open[&id];
        let before = if o.plain { vec![] } else { self.talk.before(now) };
        let apps = self.connected();
        let tools: Vec<Tool> = if self.set.gemini_apps { apps.iter().flat_map(|(id, h)| h.commands.iter().filter(|c| !c.private).map(move |c| Tool { app: id.clone(), command: c.id.clone(), examples: c.texts.clone() })).collect() } else { vec![] };
        let data: Vec<(String, Option<String>)> = apps.iter().filter(|(_, h)| !h.commands.is_empty()).map(|(i, h)| (h.name.clone(), self.shared.get(i).filter(|_| self.allowed(i).share).cloned())).collect();
        let body = gemini::request(&self.open[&id].question, &self.pack.english, &tools, &data, before);
        json!({ "id": id, "do": "gemini", "model": gemini::MODELS[self.open[&id].model], "key": self.set.gemini_key, "body": body, "wait": wait })
    }

    fn gemini(&mut self, q: &Value) -> Value {
        let (id, now) = (q["id"].as_u64().unwrap_or(0), q["now"].as_u64().unwrap_or(0));
        let Some(o) = self.open.get_mut(&id) else { return json!({ "do": "nothing" }) };
        let (a, content) = gemini::answer(q["status"].as_u64().unwrap_or(0) as u32, &q["body"], o.model, o.tried, o.plain);
        match a {
            Answer::Again { model, wait, plain } => { o.tried = if model == o.model { o.tried + 1 } else { 1 }; o.model = model; o.plain = plain; self.send(id, now, wait) }
            // it was only asked because an app found nothing: then what the app said counts
            Answer::Fail(_) if !o.then.is_empty() => { let t = o.then.clone(); self.finish(id, "phone", t) }
            Answer::Fail(why) => self.finish(id, "gemini", format!("{}: {why}", self.pack.say("no_answer", &[("app", "Gemini")]))),
            Answer::Say(t) => {
                let asked = gemini::turn("user", json!({ "text": o.question }));
                if let Some(c) = content { self.talk.add(now, vec![asked, c]) }
                self.finish(id, "gemini", t)
            }
            Answer::Run { app, command, free } => {
                let question = o.question.clone();
                // it may only call what it was offered, whatever it says
                let there = self.set.gemini_apps && self.connected().iter().any(|(i, h)| *i == app && h.commands.iter().any(|c| c.id == command && !c.private));
                if there { self.run(id, app, command, free, false, content, &question) } else { let s = self.pack.say("failed", &[]); self.finish(id, "gemini", s) }
            }
        }
    }
}
