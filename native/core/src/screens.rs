//! What is on each page, as a list of parts. A painter draws every kind of part once (`KINDS`) and knows nothing else about a page.
use crate::tryout::{self, Fits, Tryout};
use crate::core::Core;
use crate::suite::{self, KNOWN};
use serde_json::{Value, json};

/// A painter that misses one of these fails the build (tests/painter.rs).
pub const KINDS: &[&str] = &["toggle", "text", "secret", "pick", "level", "button", "note", "link", "look", "say"];

fn toggle(id: &str, label: &str, on: bool, note: &str) -> Value { json!({ "kind": "toggle", "id": id, "label": label, "on": on, "note": note }) }
fn note(t: impl Into<String>) -> Value { json!({ "kind": "note", "label": t.into() }) }
fn bad(t: impl Into<String>) -> Value { json!({ "kind": "note", "label": t.into(), "bad": true }) }
/// `does`: what the app around the core has to do
fn button(label: impl Into<String>, does: impl Into<String>, strong: bool) -> Value { json!({ "kind": "button", "label": label.into(), "id": does.into(), "strong": strong }) }
fn link(to: impl Into<String>, icon: &str, label: &str, about: impl Into<String>) -> Value { json!({ "kind": "link", "id": to.into(), "icon": icon, "label": label, "note": about.into() }) }
fn section(title: &str, rows: Vec<Value>) -> Value { json!({ "title": title, "rows": rows }) }
fn page(title: &str, sections: Vec<Value>) -> Value { json!({ "title": title, "sections": sections }) }

fn fact(c: &Core, k: &str) -> bool { c.facts[k] == true }

/// Where a download stands: `facts.busy` is `{id, percent}`, `facts.trouble` is `{id, text}`.
fn progress(c: &Core, id: &str) -> Option<Value> {
    let (b, t) = (&c.facts["busy"], &c.facts["trouble"]);
    if b["id"] == id { return Some(note(match b["percent"].as_u64() { Some(p) => format!("Downloading… {p} %"), None => "One moment…".into() })) }
    (t["id"] == id).then(|| bad(t["text"].as_str().unwrap_or("That did not work")))
}

/// What TurboSuite runs on, as it is called. The app around the core says `desktop` on a computer.
fn machine(c: &Core) -> &'static str { if fact(c, "desktop") { "computer" } else { "phone" } }

fn language(c: &Core) -> Vec<Value> {
    let options: Vec<Value> = c.index.as_array().into_iter().flatten().map(|l| {
        let code = l["code"].as_str().unwrap_or("");
        json!({ "id": code, "label": if c.has_pack(code) { l["name"].as_str().unwrap_or("").to_string() } else { format!("{} · {} MB", l["name"].as_str().unwrap_or(""), l["mb"]) } })
    }).collect();
    let mut rows = vec![json!({ "kind": "pick", "id": "do:language", "label": "Language", "value": c.set.language, "options": options })];
    if let Some(p) = progress(c, "language") { rows.push(p) }
    let better = c.better().filter(|_| !fact(c, "better_ready"));
    if !fact(c, "speech_ready") || better.is_some() {
        let mb = better.map_or(0, |b| b.mb) + if fact(c, "speech_ready") { 0 } else { c.pack.speech.mb };
        rows.push(note(format!("TurboSuite listens on the {} itself. That needs a download of about {mb} MB, once.", machine(c))));
        match progress(c, "speech") { Some(p) => { if c.facts["busy"]["id"] != "speech" { rows.push(button("Try again", "speech", true)) } rows.push(p) } None => rows.push(button("Download", "speech", true)) }
    }
    if c.set.language != "en" { rows.push(note("The apps' own commands are in English for now. In this language Gemini passes them on.")) }
    rows
}

fn permissions(c: &Core, all: bool) -> Vec<Value> {
    let mut r = vec![];
    if !fact(c, "mic") { r.push(note("The microphone is used on this phone only. What you say is never sent anywhere as sound.")); r.push(button("Allow the microphone", "allow:mic", true)) }
    if !fact(c, "notify") { r.push(button("Allow notifications", "allow:notify", false)) }
    if !fact(c, "overlay") { r.push(note("To open apps and navigation while another app, or the car, is on the screen, Android asks for \"Display over other apps\".")); r.push(button("Allow opening apps", "allow:overlay", false)) }
    if all && !fact(c, "battery") { r.push(note("Android may stop listening to save battery.")); r.push(button("Let it run in the background", "allow:battery", false)) }
    if r.is_empty() { r.push(note("Everything it needs is allowed.")) }
    r
}

fn gemini(c: &Core) -> Vec<Value> {
    vec![json!({ "kind": "secret", "id": "gemini_key", "label": "Gemini key", "value": c.set.gemini_key }),
        note("For questions no app can answer. The words you said go to Google then. A key is free at aistudio.google.com/apikey. Without one, everything else still works.")]
}
fn home(c: &Core) -> Vec<Value> {
    let mut r = vec![json!({ "kind": "text", "id": "do:home", "label": "Home address", "value": c.set.home.as_ref().map_or("", |h| &h.text) })];
    if let Some(h) = &c.set.home { r.push(note(format!("Found: {}", h.label))) }
    if let Some(p) = progress(c, "home") { r.push(p) }
    r
}

fn app_row(c: &Core, id: &str) -> Value {
    let here = c.here.iter().find(|(i, _)| i == id).map(|(_, h)| h);
    let about = suite::known(id).map_or("", |k| k.about);
    let state = match here {
        None => "Not installed".to_string(),
        Some(_) if c.allowed(id).connected => "Connected".into(),
        Some(h) if h.commands.is_empty() => format!("Installed · {}", h.version),
        Some(_) => "Can be connected".into(),
    };
    let mut l = link(format!("app:{id}"), id, &c.name(id), if about.is_empty() { state.clone() } else { format!("{about} · {state}") });
    l["package"] = json!(here.map(|h| &h.package));
    if c.update(id).is_some() { l["badge"] = json!("Update") }
    l
}

fn on_phone(c: &Core, t: &Tryout) -> Fits {
    let h = &c.facts["on_phone"][&t.package];
    tryout::fits(t.code, &t.cert, h["code"].as_u64().map(|n| (n, h["cert"].as_str().unwrap_or(""))))
}

fn try_row(c: &Core, t: &Tryout) -> Value {
    let mut l = link(format!("try:{}", t.package), "box", &format!("{} · {}", t.name, t.title), on_phone(c, t).short());
    l["badge"] = json!("Try-out");
    if !c.facts["on_phone"][&t.package].is_null() { l["package"] = json!(t.package) }
    l
}

fn tried(c: &Core, package: &str) -> Value {
    let Some(t) = c.tryouts.iter().find(|t| t.package == package) else { return page("Try-out", vec![section("Try-out", vec![note("This try-out is no longer offered.")])]) };
    let fits = on_phone(c, t);
    let mut r = vec![note("A try-out is a test build, not a release: expect rough edges.")];
    if !t.notes.is_empty() { r.push(note(t.notes.clone())) }
    r.push(note(format!("Version {}", t.version)));
    r.push(if fits.can() { note(fits.long()) } else { bad(fits.long()) });
    if fits.can() { r.push(button("Install the try-out", format!("tryout:{}", t.package), true)) }
    if let Some(p) = progress(c, &format!("tryout:{}", t.package)) { r.push(p) }
    let title = format!("{} · {}", t.name, t.title);
    page(&title, vec![section("Try-out", r)])
}

/// An app that is not for this phone: what it is and where to get it.
fn elsewhere(p: &suite::Page) -> Value {
    page(p.name, vec![section(p.name, vec![note(p.more), note(format!("Works on: {}.", p.on)), button("Its page on GitHub", format!("web:{}", suite::web(p)), true)])])
}

fn app(c: &Core, id: &str) -> Value {
    let here = c.here.iter().find(|(i, _)| i == id).map(|(_, h)| h);
    let (name, a) = (c.name(id), c.allowed(id));
    let mut s = vec![];
    let mut top = vec![];
    let lib = suite::library(id);
    if let Some(p) = lib { top.push(note(p.more)); top.push(note(format!("Works on: {}.", p.on))) }
    match here {
        Some(h) => {
            top.push(note(format!("Version {}", h.version)));
            match c.update(id) { Some(r) => top.push(button(format!("Update to {}", r.version), format!("install:{id}"), true)), None => if c.releases.contains_key(id) { top.push(note("This is the newest version.")) } }
            top.push(button("Open", format!("open:{}", h.package), false));
        }
        None => { top.push(button(format!("Install {name}"), format!("install:{id}"), true)); top.push(note("It comes from the TurboSuite's own releases on GitHub. Android asks you before it installs anything.")) }
    }
    if let Some(p) = progress(c, &format!("install:{id}")) { top.push(p) }
    if let Some(p) = lib { top.push(button("Its page on GitHub", format!("web:{}", suite::web(p)), false)) }
    s.push(section(&name, top));
    if let Some(h) = here {
        if h.commands.is_empty() { s.push(section("Voice", vec![note(if c.update(id).is_some() { format!("This version of {name} takes no voice commands. Update it: the newer one may.") } else { format!("{name} takes no voice commands yet. They come with one of its next updates.") })])) } else {
            let mut r = vec![toggle(&format!("connect:{id}"), "Connect", a.connected, &format!("Lets you use {name} by voice, here and in the car. Off: TurboSuite leaves it alone."))];
            if a.connected { r.push(toggle(&format!("share:{id}"), &format!("Let Gemini read what is in {name}"), a.share, "Sent to Google with each question Gemini answers. Off: Gemini can use the app but not look into it.")) }
            s.push(section("Voice", r));
            if id == "music" && a.connected && fact(c, "music_pairs") {
                s.push(section("In the car", vec![
                    toggle("pair:inside", "Talk button in TurboMusic", c.pairing() == "inside", "TurboMusic's screen in the car gets TurboSuite's talk button, and stays TurboMusic's."),
                    if c.facts["car_version"].is_string() { toggle("pair:instead", "TurboMusic inside TurboDroid Auto", c.pairing() == "instead", "TurboMusic leaves the car's list of apps. You play it from TurboDroid Auto's screen.") } else { link("car", "car", "TurboMusic inside TurboDroid Auto", "Install TurboDroid Auto first") }]));
            }
            s.push(section("You can say", h.commands.iter().map(|k| { let mut v = json!({ "kind": "say", "label": spoken(&k.texts[0]) }); if k.private { v["note"] = json!("Stays on this phone. Gemini cannot ask for it.") } v }).collect()));
        }
    }
    page(&name, s)
}
/// A sentence as somebody would say it: the first choice of each group, the free words as "…". What may be left out is left out, but for small words
/// such as "my", without which it would sound clipped.
fn spoken(s: &str) -> String {
    /// up to the end of this choice; the other choices of the group are passed over
    fn part(c: &[char], at: &mut usize) -> String {
        let mut out = String::new();
        while *at < c.len() {
            let piece = match c[*at] {
                '|' | ')' => break,
                '(' => {
                    *at += 1; let first = part(c, at);
                    while c.get(*at) == Some(&'|') { *at += 1; part(c, at); }
                    *at += 1; first
                }
                '.' => { *at += 1; while *at < c.len() && c[*at] != '.' { *at += 1 } *at += 1; "…".into() }
                x if x == ' ' || x == '?' => { *at += 1; out.push(' '); continue }
                _ => { let from = *at; while *at < c.len() && !matches!(c[*at], ' ' | '(' | ')' | '|' | '.' | '?') { *at += 1 } c[from..*at].iter().collect() }
            };
            if c.get(*at) != Some(&'?') || matches!(piece.trim(), "my" | "the" | "a" | "any" | "our") { out.push_str(&piece) }
        }
        out
    }
    let c: Vec<char> = s.chars().collect();
    let t = part(&c, &mut 0).split_whitespace().collect::<Vec<_>>().join(" ");
    let mut c = t.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

/// TurboDroid Auto is an app of its own: installed from here, by whoever wants the car.
fn car(c: &Core) -> Value {
    let mut r = vec![note("TurboDroid Auto is a small app of its own that puts TurboSuite in Android Auto, with a talk button. With TurboMusic connected it shows what is playing too.")];
    match c.facts["car_version"].as_str() {
        Some(v) => {
            r.push(note(format!("Installed, version {v}.")));
            if let Some(u) = c.update(suite::CAR) { r.push(button(format!("Update to {}", u.version), "install:car", true)) }
        }
        None => r.push(button("Install TurboDroid Auto", "install:car", true)),
    }
    if let Some(p) = progress(c, "install:car") { r.push(p) }
    let mut s = vec![section("TurboDroid Auto", r)];
    if !c.facts["car_version"].is_null() {
        s.push(section("", vec![toggle("car_mark", "Mark what was asked in the car", c.set.car_mark, "Those questions are shown in blue."), note("Not in the list of apps? In Android Auto's settings, tap the version ten times, then turn on Unknown sources in the developer settings.")]));
    }
    page("In the car", s)
}

fn understanding(c: &Core) -> Vec<Value> {
    if c.pack.better.is_empty() { return vec![] }
    let mut o = vec![json!({ "id": "", "label": "Quick" })];
    o.extend(c.pack.better.iter().map(|b| json!({ "id": b.id, "label": format!("{} · {} MB", if b.id == "best" { "Best" } else { "Good" }, b.mb) })));
    vec![json!({ "kind": "pick", "id": "better", "label": "Understanding", "value": c.set.better, "options": o }),
        note(format!("Good and Best read each sentence a second time with a stronger model, still on the {0}. With an accent they make far fewer mistakes. Best needs a {0} with memory to spare and answers a little later.", machine(c)))]
}
fn learned(c: &Core) -> Vec<Value> {
    let mut r = vec![note("Did it hear you wrong? Tap your words in the conversation and put them right: it does what you meant, and remembers.")];
    r.extend(c.set.fixes.iter().enumerate().rev().map(|(i, f)| button(format!("Forget \"{}\" is \"{}\"", f.heard, f.meant), format!("unlearn:{i}"), false)));
    r
}
fn wake(c: &Core, about: &str) -> Value { toggle("wake", &format!("Listen for \"{}\"", spoken(&c.pack.wake.phrase)), c.set.wake, about) }
fn key_conversation(c: &Core) -> Vec<Value> {
    vec![section("Key", gemini(c)), section("Conversation", vec![note("Gemini remembers the last few questions for ten minutes."), button("Forget them now", "clear", false)])]
}

/// The pages that are different on a computer. There is no car, Android's permissions or APKs there, and the other apps are fetched from their own pages.
fn desktop(c: &Core, id: &str) -> Option<Value> {
    let s = &c.set;
    Some(match id {
        "welcome" => page("Welcome to TurboSuite", vec![section("Speech", language(c)), section("Gemini", gemini(c)), section("", vec![button("Start", "welcomed", true)])]),
        "apps" => {
            let mut all = vec![section("The suite", suite::LIBRARY.iter().map(|p| link(format!("lib:{}", p.id), p.id, p.name, format!("{} · {}", p.about, p.on))).collect())];
            let mut u = vec![note(format!("TurboSuite {}", c.facts["version"].as_str().unwrap_or("?")))];
            if let Some(r) = c.update(suite::SELF) { u.push(button(format!("Update to {}", r.version), "install:suite", true)) }
            if let Some(p) = progress(c, "check") { u.push(p) }
            u.push(button("Check for updates", "check", false));
            all.push(section("This app", u));
            page("Apps", all)
        }
        "settings" => page("Settings", vec![section("", vec![
            link("voice", "mic", "Listening", "Wake word, language, microphone"), link("gemini", "sparkles", "Gemini", if s.gemini_key.is_empty() { "Off" } else { "Its key" }),
            link("look", "palette", "Look", "Style and colours"), link("about", "info", "About", "Version and licences")])]),
        "voice" => {
            let mut l = language(c);
            l.extend(understanding(c));
            page("Listening", vec![
                section("Wake word", vec![wake(c, "Everything is heard on the computer itself, while TurboSuite is open.")]),
                section("Language", l),
                section("What it learned from you", learned(c)),
                section("Microphone", vec![json!({ "kind": "level", "id": "gain", "label": "Boost", "value": s.gain, "from": 1.0, "to": 8.0, "steps": 14, "text": format!("{}×", (s.gain * 10.0).round() / 10.0) })]),
                section("Answers", vec![toggle("speak_typed", "Read answers aloud when I type", s.speak_typed, "What you ask by voice is always answered aloud.")])])
        }
        "gemini" => page("Gemini", key_conversation(c)),
        "about" => page("About", vec![section("TurboSuite", vec![note(format!("Version {}", c.facts["version"].as_str().unwrap_or("?")))]),
            section("Made with", vec![note("Speech recognition: Vosk and sherpa-onnx (Apache 2.0), and the Parakeet models by NVIDIA and Suno.ai (CC BY 4.0), converted to ONNX. egui (MIT or Apache 2.0). Lucide icons (ISC). Geist and Albert Sans (OFL)."), note("TurboSuite is licensed under the PolyForm Noncommercial License 1.0.0.")])]),
        _ => return None,
    })
}

pub fn screen(c: &Core, id: &str) -> Value {
    let s = &c.set;
    if fact(c, "desktop") { if let Some(page) = desktop(c, id) { return page } }
    if let Some(id) = id.strip_prefix("app:") { return app(c, id) }
    if let Some(p) = id.strip_prefix("lib:").and_then(suite::library) { return elsewhere(p) }
    if let Some(package) = id.strip_prefix("try:") { return tried(c, package) }
    match id {
        "welcome" => {
            let found: Vec<&(String, suite::Here)> = c.here.iter().filter(|(_, h)| !h.commands.is_empty()).collect();
            let mut apps = vec![note("TurboSuite only touches an app after you connect it. You can change this at any time.")];
            apps.extend(found.iter().map(|(id, h)| toggle(&format!("connect:{id}"), &h.name, c.allowed(id).connected, "")));
            if found.is_empty() { apps.push(note("None of your apps can be connected yet. You can install them on the Apps page.")) }
            page("Welcome to TurboSuite", vec![
                section("Speech", language(c)), section("Permissions", permissions(c, false)), section("Your apps", apps),
                section("Gemini", gemini(c)), section("Home", home(c)), section("", vec![button("Start", "welcomed", true)])])
        }
        "apps" => {
            let mut ids: Vec<&str> = KNOWN.iter().map(|k| k.id).collect();
            ids.extend(c.here.iter().map(|(i, _)| i.as_str()).filter(|i| suite::known(i).is_none()));
            let (on, off): (Vec<&str>, Vec<&str>) = ids.into_iter().partition(|i| c.here.iter().any(|(h, _)| h == i));
            let mut all = vec![];
            if !on.is_empty() { all.push(section("On this phone", on.iter().map(|i| app_row(c, i)).collect())) }
            if !off.is_empty() { all.push(section("More from the suite", off.iter().map(|i| app_row(c, i)).collect())) }
            let other: Vec<Value> = suite::LIBRARY.iter().filter(|p| suite::known(p.id).is_none() && !c.here.iter().any(|(h, _)| h == p.id)).map(|p| link(format!("lib:{}", p.id), p.id, p.name, format!("{} · {}", p.about, p.on))).collect();
            if !other.is_empty() { all.push(section("For computers and the web", other)) }
            let mut add = link("car", "car", "TurboDroid Auto", if c.facts["car_version"].is_null() { "TurboSuite in Android Auto · Not installed" } else { "TurboSuite in Android Auto · Installed" });
            if c.update(suite::CAR).is_some() { add["badge"] = json!("Update") }
            all.push(section("Add-ons", vec![add]));
            if !c.tryouts.is_empty() { all.push(section("Try-outs", c.tryouts.iter().map(|t| try_row(c, t)).collect())) }
            let mut u = vec![button("Check for updates", "check", false)];
            if let Some(p) = progress(c, "check") { u.insert(0, p) }
            all.push(section("", u));
            page("Apps", all)
        }
        "settings" => page("Settings", vec![section("", vec![
            link("voice", "mic", "Listening", "Wake word, language, microphone"), link("gemini", "sparkles", "Gemini", if s.gemini_key.is_empty() { "Off" } else { "Its key and what it may do" }),
            link("places", "house", "Places", "Your home address"), link("car", "car", "In the car", "Android Auto"), link("look", "palette", "Look", "Style and colours"),
            link("permissions", "shield", "Permissions", if fact(c, "mic") && fact(c, "overlay") { "All set" } else { "Something is missing" }), link("about", "info", "About", c.update(suite::SELF).map_or("Version, updates, licences".into(), |r| format!("Update to {}", r.version)))].into_iter().map(|mut l| { if l["id"] == "about" && c.update(suite::SELF).is_some() { l["badge"] = json!("Update") } l }).collect())]),
        "voice" => {
            let mut l = language(c);
            l.extend(understanding(c));
            page("Listening", vec![
                section("Wake word", vec![wake(c, "Everything is heard on the phone itself. A notification shows while it listens."), note("Android only lets this start while TurboSuite is on the screen: open the app once after restarting the phone.")]),
                section("Language", l),
                section("What it learned from you", learned(c)),
                section("Microphone", vec![json!({ "kind": "level", "id": "gain", "label": "Boost", "value": s.gain, "from": 1.0, "to": 8.0, "steps": 14, "text": format!("{}×", (s.gain * 10.0).round() / 10.0) }), toggle("duck", "Turn music down while it listens and talks", s.duck, "")]),
                section("Answers", vec![toggle("speak_typed", "Read answers aloud when I type", s.speak_typed, "What you ask by voice is always answered aloud.")])])
        }
        "gemini" => page("Gemini", vec![section("Key", gemini(c)), section("Your apps", vec![toggle("gemini_apps", "Let Gemini use connected apps", s.gemini_apps, "It can add a task or play a song when you ask in your own words. It can never have your notes or tasks read out."), note("Whether it may look into an app is set for each app, on the app's own page.")]), section("Conversation", vec![note("Gemini remembers the last few questions for ten minutes."), button("Forget them now", "clear", false)])]),
        "places" => page("Places", vec![section("Home", home(c))]),
        "car" => car(c),
        "look" => page("Look", vec![section("Style and colours", vec![json!({ "kind": "look", "id": "look", "style": s.style, "palette": s.palette, "follow": s.follow })])]),
        "permissions" => page("Permissions", vec![section("", permissions(c, true))]),
        "about" => {
            let mut r = vec![note(format!("Version {}", c.facts["version"].as_str().unwrap_or("?")))];
            if let Some(u) = c.update(suite::SELF) { r.push(button(format!("Update to {}", u.version), "install:suite", true)) }
            r.push(button("Check for updates", "check", false));
            for id in ["check", "install:suite"] { if let Some(p) = progress(c, id) { r.push(p) } }
            page("About", vec![section("TurboSuite", r), section("Made with", vec![note("Speech recognition: Vosk and sherpa-onnx (Apache 2.0), and the Parakeet models by NVIDIA and Suno.ai (CC BY 4.0), converted to ONNX. Backdrop (Apache 2.0). Liquid glass menus (MIT). Lucide icons (ISC). Geist and Albert Sans (OFL)."), note("TurboSuite is licensed under the PolyForm Noncommercial License 1.0.0.")])])
        }
        _ => page("", vec![]),
    }
}

#[cfg(test)]
mod tests {
    #[test] fn spoken() {
        for (a, b) in [("add .item. to (my|the)? (to do|todo)", "Add … to my to do"), ("play the? music", "Play the music"), ("(find|search|look) (me)? (for)? (a|the|my)? recipe (for|with) .dish.", "Find a recipe for …"),
            ("(is|are) there (any|some)? .item. (left|in the (pantry|kitchen))", "Is there any … left"), ("(play)? next (song|track)", "Next song"), ("what's playing", "What's playing")] { assert_eq!(super::spoken(a), b) }
    }
}
