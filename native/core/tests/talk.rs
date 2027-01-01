//! Whole conversations, the way the Android app has them.
use serde_json::{Value, json};
use turbosuite_core::Core;

struct Phone { core: Core, dir: std::path::PathBuf }
impl Drop for Phone { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.dir); } }
impl Phone {
    fn new(name: &str) -> Phone {
        let dir = std::env::temp_dir().join(format!("turbosuite-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir); std::fs::create_dir_all(&dir).unwrap();
        let mut p = Phone { core: Core::open(&dir), dir };
        p.ask("apps", json!({ "apps": [
            { "package": "turbonzl.turbokeep.android", "version": "2026.12.1", "describe": { "name": "TurboKeep", "commands": [{ "id": "add_item", "sentences": ["add .item. to (my|the)? (tasks|to do list|list)", "remind me to .item."] }, { "id": "read_list", "sentences": ["what's on (my|the)? (tasks|list)"] }] } },
            { "package": "app.turbomusic.android", "version": "2026.12.166", "describe": { "name": "TurboMusic", "commands": [{ "id": "play", "sentences": ["play (the)? music", "play"] }, { "id": "pause", "sentences": ["pause", "stop"] }, { "id": "play_query", "sentences": ["play .query."] }] } }] }));
        p.ask("installed", json!({ "names": [["HERE WeGo", "com.here.app.maps"], ["TurboKeep", "turbonzl.turbokeep.android"]] }));
        p
    }
    fn ask(&mut self, op: &str, q: Value) -> Value { let a = self.core.ask(op, &q); assert!(a.get("error").is_none(), "{op}: {a}"); a }
    fn set(&mut self, id: &str, v: Value) { self.ask("set", json!({ "id": id, "value": v })); }
    fn say(&mut self, t: &str) -> Value { self.ask("heard", json!({ "text": t, "now": 1000, "time": "3:05 pm", "date": "Saturday" })) }
    fn all(&mut self) { for a in ["keep", "music"] { self.set(&format!("connect:{a}"), json!(true)) } }
}

#[test] fn nothing_is_connected_until_asked() {
    let mut p = Phone::new("optin");
    assert_eq!(p.say("add milk to my tasks")["say"], "I don't know that one");
    p.set("connect:keep", json!(true));
    let a = p.say("add milk to my tasks");
    assert_eq!((&a["do"], &a["package"], &a["captures"]["item"]), (&json!("run"), &json!("turbonzl.turbokeep.android"), &json!("milk")));
    assert_eq!(p.say("play music")["do"], "say");
}
#[test] fn routes() {
    let mut p = Phone::new("routes"); p.all();
    for (t, c) in [("play music", "play"), ("Play Like That.", "play_query"), ("pause", "pause"), ("what's on my tasks", "read_list"), ("stop", "pause")] { assert_eq!(p.say(t)["command"], c, "{t}") }
    assert_eq!(p.say("what time is it")["say"], "It's 3:05 pm");
    assert_eq!(p.say("open here we go")["package"], "com.here.app.maps");
    assert_eq!(p.say("open the pod bay doors")["say"], "I don't know that one");
    assert_eq!(p.say("navigate to thames")["place"], "thames");
    assert_eq!(p.say("navigate home")["say"], "Add your home address in the settings first");
    p.set("home", json!({ "text": "1 A St", "label": "1 A Street", "lat": -37.0, "lon": 175.0 }));
    assert_eq!(p.say("take me home")["lat"], -37.0);
    let a = p.say("torch on"); assert_eq!(a["on"], true);
    assert_eq!(p.ask("ran", json!({ "id": a["id"], "ok": true }))["say"], "Torch on");
    assert_eq!(p.say("never mind")["do"], "stop");
}
#[test] fn two_readings_of_one_sentence() {
    let mut p = Phone::new("readings"); p.all(); p.set("gemini_key", json!("k"));
    let hear = |p: &mut Phone, a: &str, b: &str| p.ask("heard", json!({ "text": a, "also": b, "spoken": true, "woke": true, "now": 1000, "time": "3:05" }));
    assert_eq!(hear(&mut p, "Hey Turbo, what time is it?", "oh what time is it")["say"], "It's 3:05");
    assert_eq!(hear(&mut p, "So what time is it", "oh what time is it")["say"], "It's 3:05");
    // the better reading matches nothing, the other one does
    assert_eq!(hear(&mut p, "Hey Turbo, plays some musics", "bow play music")["command"], "play");
    // both match: the better one counts
    assert_eq!(hear(&mut p, "Hey Turbo, play Isaiah Rashad.", "play isaiah russia")["captures"]["query"], "isaiah rashad");
    let a = hear(&mut p, "Hey Turbo, why is the sky blue?", "why is this guy blue");
    assert_eq!((&a["do"], &a["body"]["contents"][0]["parts"][0]["text"]), (&json!("gemini"), &json!("why is the sky blue?")));
    assert_eq!(hear(&mut p, "Hey Turbo.", "")["do"], "nothing");
}
#[test] fn learns_from_a_correction() {
    let mut p = Phone::new("fixes"); p.all();
    let hear = |p: &mut Phone, t: &str| p.ask("heard", json!({ "text": t, "spoken": true, "now": 1000 }));
    let a = hear(&mut p, "Play Isaiah Russia."); assert_eq!(a["captures"]["query"], "isaiah russia");
    p.ask("fix", json!({ "id": a["id"], "text": "play Isaiah Rashad" }));
    assert_eq!(hear(&mut p, "play russia")["captures"]["query"], "rashad");
    // typed words are meant as they are
    assert_eq!(p.say("play russia")["captures"]["query"], "russia");
    p.set("unlearn:0", Value::Null); assert_eq!(hear(&mut p, "play russia")["captures"]["query"], "russia");
}
#[test] fn timers() {
    let mut p = Phone::new("timers");
    assert_eq!(p.say("set a timer for an hour and a half")["say"], "Timer set for 1 hour and 30 minutes");
    p.say("set a five minute timer"); p.say("timer ten minutes");
    assert_eq!(p.ask("state", json!({}))["timers"], json!([1300, 1600, 6400]));
    assert_eq!(p.say("how long is left")["say"], "5 minutes left");
    assert_eq!(p.ask("timer_done", json!({ "now": 1300 }))["say"], "Your timer is done");
    assert_eq!(p.ask("timer_done", json!({ "now": 1300 })), json!({}));
    assert_eq!(p.say("set a timer for eggs")["say"], "How long should the timer be?");
    assert_eq!(p.say("cancel all my timers")["say"], "Timer cancelled");
    assert_eq!(p.say("cancel the timer")["say"], "No timer is running");
}
fn text(t: &str) -> Value { json!({ "candidates": [{ "content": { "role": "model", "parts": [{ "text": t }] } }] }) }
fn call(c: &str) -> Value { json!({ "candidates": [{ "content": { "role": "model", "parts": [{ "functionCall": { "name": "run_app_command", "args": { "command": c, "query": "Humble" } } }] } }] }) }

#[test] fn gemini_remembers_and_only_sees_what_is_shared() {
    let mut p = Phone::new("gemini"); p.all(); p.set("gemini_key", json!(" k "));
    p.ask("shared", json!({ "app": "music", "text": "Songs: Humble" }));
    let a = p.say("recommend me a song");
    let body = a["body"].to_string();
    assert!(a["key"] == "k" && !body.contains("Songs: Humble") && body.contains("music/play_query"));
    assert!(!body.contains("read_list") && !body.contains("on my tasks"));
    assert_eq!(p.ask("gemini", json!({ "id": a["id"], "status": 200, "body": text("How about Humble?"), "now": 1001 }))["say"], "How about Humble?");
    p.set("share:music", json!(true)); p.ask("shared", json!({ "app": "music", "text": "Songs: Humble" }));
    let a = p.say("yes please");
    assert!(a["body"].to_string().contains("Songs: Humble") && a["body"]["contents"].as_array().unwrap().len() == 3);
    let r = p.ask("gemini", json!({ "id": a["id"], "status": 200, "body": call("music/play_query"), "now": 1002 }));
    assert_eq!((&r["do"], &r["captures"]["query"]), (&json!("run"), &json!("Humble")));
    assert_eq!(p.ask("ran", json!({ "id": r["id"], "ok": true, "say": "Playing Humble", "now": 1003 }))["say"], "Playing Humble");
    let l = p.ask("chat", json!({})); let l = l.as_array().unwrap().last().unwrap().clone();
    assert_eq!((&l["by"], &l["name"], &l["busy"]), (&json!("music"), &json!("TurboMusic"), &json!(false)));
    assert!(p.say("who sings that one")["body"].to_string().contains("Playing Humble"));
    p.set("share:music", json!(false));
    assert!(!p.say("who sings that one")["body"].to_string().contains("Playing Humble"));
}
#[test] fn gemini_cannot_have_private_things_read() {
    let mut p = Phone::new("private"); p.all(); p.set("gemini_key", json!("k"));
    let a = p.say("tell me about my day");
    assert_eq!(p.ask("gemini", json!({ "id": a["id"], "status": 200, "body": call("keep/read_list"), "now": 1 }))["say"], "That did not work");
    // read out by the phone itself: nothing of it reaches Gemini afterwards
    let a = p.say("what's on my tasks"); p.ask("ran", json!({ "id": a["id"], "ok": true, "say": "SECRET" }));
    assert!(!p.say("and what does that mean")["body"].to_string().contains("SECRET"));
    // an app that was let go cannot be called any more, even by an answer that was on its way
    let a = p.say("hm play something"); p.set("connect:music", json!(false));
    assert_eq!(p.ask("gemini", json!({ "id": a["id"], "status": 200, "body": call("music/play_query") }))["do"], "say");
}
#[test] fn gemini_helps_when_an_app_finds_nothing() {
    let mut p = Phone::new("helps"); p.all(); p.set("gemini_key", json!("k"));
    let ask = |p: &mut Phone| { let a = p.say("play a recommendation"); assert_eq!(a["command"], "play_query"); p.ask("ran", json!({ "id": a["id"], "ok": false, "say": "I could not find it", "now": 1000 })) };
    let a = ask(&mut p); assert_eq!((&a["do"], &a["body"]["contents"][0]["parts"][0]["text"]), (&json!("gemini"), &json!("play a recommendation")));
    let r = p.ask("gemini", json!({ "id": a["id"], "status": 200, "body": call("music/play_query"), "now": 1001 })); assert_eq!(r["do"], "run");
    // it only gets one go
    assert_eq!(p.ask("ran", json!({ "id": r["id"], "ok": false, "say": "Not that either", "now": 1002 }))["say"], "Not that either");
    // Gemini cannot help: what the app said stands
    let a = ask(&mut p); assert_eq!(p.ask("gemini", json!({ "id": a["id"], "status": 403, "body": {} }))["say"], "I could not find it");
    p.set("gemini_apps", json!(false)); assert_eq!(ask(&mut p)["say"], "I could not find it");
    // an app that asks back, or has said its last word, is not talked over
    p.set("gemini_apps", json!(true));
    let a = p.say("play a song"); assert_eq!(p.ask("ran", json!({ "id": a["id"], "ok": false, "say": "Which one?" }))["say"], "Which one?");
    let a = p.say("play a song"); assert_eq!(p.ask("ran", json!({ "id": a["id"], "ok": false, "final": true, "say": "The server is away" }))["say"], "The server is away");
    // a plain command that failed says so
    let mut q = Phone::new("helps2"); q.all(); q.set("gemini_key", json!("k"));
    let a = q.say("pause"); assert_eq!(q.ask("ran", json!({ "id": a["id"], "ok": false, "say": "Nothing plays" }))["say"], "Nothing plays");
}
#[test] fn gemini_tries_the_next_model() {
    let mut p = Phone::new("models"); p.set("gemini_key", json!("k"));
    let a = p.say("why is the sky blue"); let first = a["model"].clone();
    let b = p.ask("gemini", json!({ "id": a["id"], "status": 503, "body": {} })); assert_eq!((&b["model"], &b["wait"]), (&first, &json!(1000)));
    let b = p.ask("gemini", json!({ "id": a["id"], "status": 503, "body": {} })); assert_ne!(b["model"], first);
    let b = p.ask("gemini", json!({ "id": a["id"], "status": 0, "body": {} })); assert_eq!(b["do"], "gemini");
    let b = p.ask("gemini", json!({ "id": a["id"], "status": 0, "body": {} })); assert_eq!(b["say"], "Gemini did not answer: no answer in time");
}
#[test] fn keeps_what_the_old_app_had() {
    let mut p = Phone::new("import");
    let old = json!({ "gemini_key": "abc", "home": { "text": "1 A St", "label": "1 A Street", "lat": -37.0, "lon": 175.0 }, "gain": 2.0 });
    assert_eq!(p.ask("import", old.clone())["done"], true);
    p.set("gemini_key", json!("new"));
    assert_eq!(p.ask("import", old)["done"], false);
    let again = Core::open(&p.dir);
    assert_eq!((again.set.gemini_key.as_str(), again.set.home.unwrap().lat, again.set.gain), ("new", -37.0, 2.0));
}
#[test] fn languages() {
    let mut p = Phone::new("lang");
    assert!(p.core.ask("set", &json!({ "id": "language", "value": "de" })).get("error").is_some());
    for (code, set, said, time) in [("de", "stelle einen timer auf fünfundzwanzig minuten", "Timer auf 25 Minuten gestellt", "wie spät ist es"), ("es", "pon un temporizador de una hora y media", "Temporizador de 1 hora y 30 minutos", "qué hora es"), ("fr", "mets un minuteur de vingt et une minutes", "Minuteur de 21 minutes", "quelle heure est-il"), ("it", "imposta un timer di ventitré minuti", "Timer di 23 minuti", "che ore sono")] {
        let json = std::fs::read_to_string(format!("{}/../../packs/{code}.json", env!("CARGO_MANIFEST_DIR"))).unwrap();
        p.ask("pack", json!({ "code": code, "json": json })); p.set("language", json!(code));
        assert_eq!(p.say(set)["say"], said);
        assert!(p.say(time)["say"].as_str().unwrap().contains("3:05"), "{code}");
    }
    assert!(p.core.ask("pack", &json!({ "code": "xx", "json": "{}" })).get("error").is_some());
}
#[test] fn every_page_has_parts_that_exist() {
    let mut p = Phone::new("pages"); p.all(); p.ask("facts", json!({ "version": "2026.12.1" }));
    p.ask("release", json!({ "id": "keep", "json": { "tag_name": "v2026.12.2", "assets": [{ "name": "turbokeep-2026.12.2-android.apk", "browser_download_url": "https://github.com/TurboNZL/turbokeep/releases/download/v2026.12.2/turbokeep-2026.12.2-android.apk" }] } }));
    let mut todo: Vec<String> = ["welcome", "apps", "settings"].map(String::from).to_vec(); let mut seen = 0;
    while let Some(id) = todo.pop() {
        let s = p.ask("screen", json!({ "id": id })); seen += 1;
        assert!(!s["sections"].as_array().unwrap().is_empty(), "{id} is empty");
        for r in s["sections"].as_array().unwrap().iter().flat_map(|s| s["rows"].as_array().unwrap()) {
            let k = r["kind"].as_str().unwrap(); assert!(turbosuite_core::screens::KINDS.contains(&k), "{k}");
            if k == "link" { todo.push(r["id"].as_str().unwrap().into()) }
        }
    }
    assert!(seen > 14);
    assert_eq!(p.ask("state", json!({}))["updates"], 1);
    assert_eq!(p.ask("screen", json!({ "id": "apps" })).to_string().matches("\"badge\"").count(), 1);
    assert!(p.ask("screen", json!({ "id": "app:keep" })).to_string().contains("Update to 2026.12.2"));
}
#[test] fn three_apps_do_not_get_in_each_others_way() {
    let mut p = Phone::new("three");
    let read = |f: &str| -> Value { serde_json::from_str(&std::fs::read_to_string(format!("{}/tests/{f}.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap() };
    p.ask("apps", json!({ "apps": [
        { "package": "turbonzl.turbokeep.android", "version": "1", "describe": { "commands": [{ "id": "add_item", "sentences": ["add .item. to (my|the)? (to do|todo|task|tasks|to do list|todo list|task list|list)", "remind me to .item."] }, { "id": "read_list", "sentences": ["what's on (my|the)? (to do|tasks|task list|list)"] }] } },
        { "package": "app.turbomusic.android", "version": "1", "describe": { "commands": [{ "id": "play_query", "sentences": ["play .query."] }, { "id": "now_playing", "sentences": ["what's playing"] }] } },
        { "package": "turbonzl.turbopantry.android", "version": "1", "describe": read("pantry") }] }));
    for a in ["keep", "music", "pantry"] { p.set(&format!("connect:{a}"), json!(true)) }
    p.ask("installed", json!({ "names": [["TurboPantry", "x"]] }));
    for (said, app, command, free) in [
        ("add two kilos of flour to the shopping list", "pantry", "add_item", "two kilos of flour"), ("put milk on the groceries", "pantry", "add_item", "milk"), ("we need more butter", "pantry", "add_item", "butter"), ("we're out of eggs", "pantry", "out_item", "eggs"), ("we're nearly out of milk", "pantry", "low_item", "milk"), ("i'm almost out of coffee", "pantry", "low_item", "coffee"), ("we've run out of rice", "pantry", "out_item", "rice"), ("we have run out of rice", "pantry", "out_item", "rice"), ("we ran out of bin bags", "pantry", "out_item", "bin bags"), ("buy toothpaste", "pantry", "add_item", "toothpaste"),
        ("add milk to my list", "keep", "add_item", "milk"), ("add buy milk to my tasks", "keep", "add_item", "buy milk"), ("remind me to buy milk", "keep", "add_item", "buy milk"), ("what's on my list", "keep", "read_list", ""),
        ("take milk off the shopping list", "pantry", "remove_item", "milk"), ("remove the big milk from the groceries", "pantry", "remove_item", "the big milk"), ("we don't need butter any more", "pantry", "remove_item", "butter"), ("we do not need butter", "pantry", "remove_item", "butter"),
        ("do we have any onions", "pantry", "have_item", "onions"), ("have we got rice", "pantry", "have_item", "rice"), ("is there any cheese left", "pantry", "have_item", "cheese"), ("are there any peas in the freezer", "pantry", "have_item", "peas"), ("how much sugar do we have", "pantry", "have_item", "sugar"), ("how many eggs are left", "pantry", "have_item", "eggs"),
        ("what's on the shopping list", "pantry", "read_list", ""), ("what do we need from the supermarket", "pantry", "read_list", ""), ("what do we need to buy", "pantry", "read_list", ""),
        ("what are we running low on", "pantry", "read_soon", ""), ("what are we running out of", "pantry", "read_soon", ""),
        ("find a recipe for lasagne", "pantry", "find_recipe", "lasagne"), ("do we have a recipe for chicken soup", "pantry", "find_recipe", "chicken soup"), ("what can we make with leeks", "pantry", "find_recipe", "leeks"), ("find me a recipe with pumpkin", "pantry", "find_recipe", "pumpkin"),
        ("play we need to talk", "music", "play_query", "we need to talk"), ("what's playing", "music", "now_playing", "") ] {
        let a = p.say(said);
        let l = p.ask("chat", json!({})); let by = l.as_array().unwrap().last().unwrap()["by"].clone();
        let got = a["captures"].as_object().and_then(|o| o.values().next()).and_then(|v| v.as_str()).unwrap_or("").to_string();
        assert_eq!((by.as_str().unwrap(), a["command"].as_str().unwrap_or("-"), got.as_str()), (app, command, free), "{said}");
    }
    // things people say that must not end up on a shopping list
    for said in ["i need directions to thames", "we need to leave", "i need help", "how do i make my phone faster", "what do we need to know about spiders"] {
        let a = p.say(said); assert!(a["command"].is_null(), "{said}: {}", a["command"]);
    }
}

#[test] fn try_outs_say_whether_they_install_over_what_is_there() {
    let mut p = Phone::new("tryouts");
    let base = "https://github.com/TurboNZL/turboui/releases/download/x-1/";
    let release = |tag: &str| json!({ "tag_name": tag, "assets": [{ "name": "tryout.json", "browser_download_url": format!("{base}tryout.json") }, { "name": "a.apk", "browser_download_url": format!("{base}a.apk") }] });
    let file = |package: &str, code: u64| json!({ "name": "TurboPantry", "title": "try-out 7", "notes": "n", "package": package, "versionCode": code, "version": "7", "cert": "ab".repeat(32), "apk": "a.apk" }).to_string();
    let listed = p.ask("tryouts", json!({ "json": [release("x-2"), release("x-1"), { "assets": [] }] }));
    assert_eq!(listed.as_array().unwrap().len(), 2);
    for (tag, code) in [("x-2", 7), ("x-1", 6)] { p.ask("tryout", json!({ "release": release(tag), "file": file("turbonzl.turbopantry.android", code) })); }
    p.ask("tryout", json!({ "release": release("x-3"), "file": file("com.stranger.app", 1) }));
    assert_eq!(p.ask("tryout_packages", json!({})), json!(["turbonzl.turbopantry.android"]));
    let page = |p: &mut Phone| p.ask("screen", json!({ "id": "try:turbonzl.turbopantry.android" })).to_string();
    assert!(page(&mut p).contains("new app") && page(&mut p).contains("tryout:turbonzl.turbopantry.android"));
    p.ask("facts", json!({ "on_phone": { "turbonzl.turbopantry.android": { "code": 6, "cert": "ab".repeat(32) } } }));
    assert!(page(&mut p).contains("keeps what is in it"));
    p.ask("facts", json!({ "on_phone": { "turbonzl.turbopantry.android": { "code": 6, "cert": "cd".repeat(32) } } }));
    assert!(page(&mut p).contains("another key") && !page(&mut p).contains("tryout:turbonzl"));
    // the file itself has the last word
    let no = p.core.ask("tryout_file", &json!({ "wanted": "turbonzl.turbopantry.android", "package": "com.stranger.app", "code": 9, "cert": "x" }));
    assert!(no["error"].is_string());
}

#[test] fn pairing_with_turbomusic_is_off_until_chosen() {
    let mut p = Phone::new("pairing");
    let mode = |p: &mut Phone| p.ask("state", json!({}))["pairing"].clone();
    let switches = |p: &mut Phone| p.ask("screen", json!({ "id": "app:music" })).to_string().contains("pair:inside");
    p.all();
    assert_eq!(mode(&mut p), "off");
    assert!(!switches(&mut p), "no switches for a TurboMusic that cannot pair");
    p.ask("facts", json!({ "music_pairs": true }));
    assert!(switches(&mut p));
    assert_eq!(mode(&mut p), "off");
    p.set("pair:inside", json!(true));
    assert!(!p.ask("screen", json!({ "id": "app:music" })).to_string().contains("pair:instead"), "nowhere to play without TurboDroid Auto");
    p.set("pair:instead", json!(true));
    assert_eq!(mode(&mut p), "off");
    p.ask("facts", json!({ "car_version": "1" }));
    assert_eq!(mode(&mut p), "instead");
    p.set("pair:inside", json!(false));
    assert_eq!(mode(&mut p), "instead");
    p.set("connect:music", json!(false));
    p.set("connect:music", json!(true));
    assert_eq!(mode(&mut p), "off");
}
#[test] fn a_computer_has_its_own_pages() {
    let mut p = Phone::new("desktop");
    p.ask("facts", json!({ "desktop": true, "version": "2027.1.1" }));
    let text = ["welcome", "apps", "settings", "voice", "gemini", "look", "about", "lib:music"].map(|id| p.ask("screen", json!({ "id": id })).to_string()).join("\n");
    for android in ["Android asks", "TurboDroid", "on the phone", "allow:", "Home address", "A notification"] { assert!(!text.contains(android), "a computer's pages say \"{android}\"") }
    let assets: Vec<Value> = ["turbosuite-app-2027.1.2-android.apk", "turbosuite-desktop-2027.1.2-linux.deb"].iter().map(|n| json!({ "name": n, "browser_download_url": format!("https://github.com/TurboNZL/turbosuite-app/releases/download/v2027.1.2/{n}") })).collect();
    let r = json!({ "tag_name": "v2027.1.2", "assets": assets });
    assert!(p.ask("release", json!({ "id": "suite", "json": r }))["url"].as_str().unwrap().ends_with(".deb"));
    assert!(p.ask("screen", json!({ "id": "apps" })).to_string().contains("Update to 2027.1.2"));
}
