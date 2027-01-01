//! The window: the core's pages, turned into described screens for the engine's painter, and what the person does with them sent back.

use crate::{Suite, assistant::Job, ear::Doing, get};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use turbo_egui::{Page, kit::{Glass, Palette}};
use turbo_egui_paint::{Kitchen, Painter, Sent};
use turbo_screens::*;

pub struct View {
    suite: Arc<Suite>,
    painter: Painter,
    tab: String,
    /// pages opened from the tab's page
    deeper: Vec<String>,
    wears: (String, String),
    typed: String,
    turn: u32,
}

/// The phone app's own drawings, so that both look the same: the kit has no picture for these names.
fn drawing(name: &str) -> Option<&'static str> {
    macro_rules! all { ($($n:literal $f:literal)*) => { [$(($n, include_str!(concat!("../../../apps/android/app/src/main/res/drawable/ic_", $f, ".xml")))),*] } }
    static ALL: OnceLock<HashMap<&str, &'static str>> = OnceLock::new();
    ALL.get_or_init(|| all!("mic" "mic" "sparkles" "sparkles" "car" "car" "palette" "palette" "shield" "shield" "notebookPen" "notebook_pen" "shoppingBasket" "shopping_basket" "circlePlay" "circle_play"
        "scissors" "scissors" "appWindow" "app_window" "blocks" "blocks" "messageCircle" "message_circle" "layoutGrid" "layout_grid" "square" "square")
        .into_iter().map(|(n, xml)| (n, &*xml.split("android:pathData=\"").skip(1).filter_map(|p| p.split('"').next()).collect::<Vec<_>>().join("|").leak())).collect()).get(name).copied()
}

fn icon(id: &str) -> Icon {
    match id {
        "mic" => Icon::Mic, "sparkles" => Icon::Sparkles, "house" => Icon::House, "palette" => Icon::Palette, "shield" => Icon::Shield, "info" => Icon::Info, "car" => Icon::Car,
        "music" => Icon::Music, "keep" | "docs" => Icon::NotebookPen, "pantry" => Icon::ShoppingBasket, "viewer" => Icon::CirclePlay, "cut" => Icon::Scissors, "box" => Icon::AppWindow, _ => Icon::Blocks,
    }
}

fn words() -> Words { Words::of("TurboSuite") }

fn s(v: &Value) -> String { v.as_str().unwrap_or("").to_string() }

/// One row of a core page.
fn part(row: &Value) -> Vec<Part> {
    let (id, label, note) = (s(&row["id"]), s(&row["label"]), s(&row["note"]));
    let set = || act("set").of(id.clone());
    let choices = || row["options"].as_array().into_iter().flatten().map(|o| Choice { id: s(&o["id"]), label: s(&o["label"]), group: String::new() }).collect();
    vec![match row["kind"].as_str().unwrap_or("") {
        "link" => Line { id: id.clone(), icon: Some(icon(&s(&row["icon"]))), title: label, note, badge: s(&row["badge"]), long: true, act: Some(act("go").of(id.clone())), ..Line::default() }.into(),
        "note" => text(if row["bad"] == true { Tone::Bad } else { Tone::Quiet }, label),
        "button" => { let b = button(label, act("do").of(id.clone())); if row["strong"] == true { b.strong().part() } else { b.part() } }
        "toggle" => Part::Switch { label, note, on: row["on"] == true, act: set() },
        "pick" => pick(&label, choices(), s(&row["value"]), set()),
        "level" => Part::Slider { label, said: s(&row["text"]), value: row["value"].as_f64().unwrap_or(0.0), min: row["from"].as_f64().unwrap_or(0.0), max: row["to"].as_f64().unwrap_or(1.0), steps: row["steps"].as_u64().map(|n| n as u32), act: set() },
        "look" => return vec![
            pick("Style", turbo_egui::look::all().into_iter().map(|(id, label)| Choice { id, label, group: String::new() }).collect(), s(&row["style"]), act("set").of("style")),
            switch("Follow the computer's light or dark", row["follow"] == true, act("set").of("follow")),
            Part::Appearance { act: "look".into(), search: "Search".into(), add: "New".into(), title: "TurboSuite".into(), lines: vec![("Play music".into(), "Now".into()), ("Set a timer".into(), "5 min".into())], menu: vec!["Rename".into(), "Remove".into()] }],
        "say" => Line { id: label.clone(), title: label, note, long: true, ..Line::default() }.into(),
        "secret" | "text" => return vec![Part::Field { field: input(&id, &label, s(&row["value"]), if row["kind"] == "secret" { Typing::Secret } else { Typing::Words }), save: Some(button("Save", act("save").of(id.clone())).strong()), live: None, left: None }],
        _ => return vec![],
    }]
}

impl View {
    pub fn new(ctx: &egui::Context, suite: Arc<Suite>, page: &str) -> View {
        let painter = Painter::new(ctx, "red", Kitchen { icon: drawing, ..Kitchen::new(words()) });
        let (tab, deeper) = match page { "talk" | "apps" | "settings" => (page.into(), vec![]), other => ("settings".into(), vec![other.to_string()]) };
        let mut v = View { suite, painter, tab, deeper, wears: Default::default(), typed: String::new(), turn: 0 };
        v.dress(ctx);
        v
    }

    /// The style and colours that were chosen. Following the computer changes light and dark and keeps the colour.
    fn dress(&mut self, ctx: &egui::Context) {
        let state = self.suite.ask("state", json!({}));
        let (look, mut palette) = (s(&state["style"]), s(&state["palette"]));
        if state["follow"] == true && let Some(theme) = ctx.input(|i| i.raw.system_theme) {
            let base = palette.trim_end_matches("-light").to_string();
            palette = if theme == egui::Theme::Light { format!("{base}-light") } else { base };
        }
        if self.wears != (look.clone(), palette.clone()) { self.painter.wear_look(ctx, &look, &palette); self.wears = (look, palette); }
    }

    fn core_page(&self, id: &str) -> (String, Vec<Section>) {
        let page = self.suite.ask("screen", json!({ "id": id }));
        let sections = page["sections"].as_array().into_iter().flatten().enumerate().map(|(i, sec)| {
            let rows: Vec<&Value> = sec["rows"].as_array().into_iter().flatten().collect();
            let lines = rows.iter().all(|r| r["kind"] == "link" || r["kind"] == "say");
            section(format!("{id}{i}"), s(&sec["title"]), if lines { Set::Lines } else { Set::Card }, rows.into_iter().flat_map(part).collect())
        }).collect();
        (s(&page["title"]), sections)
    }

    /// The conversation, newest first, under the box that it is typed into.
    fn talk(&self) -> Screen {
        let chat = self.suite.ask("chat", json!({}));
        let state = self.suite.ask("state", json!({}));
        let (doing, partly) = self.suite.ear.now();
        let mut sections = vec![];
        if state["gemini"] != true && chat.as_array().is_none_or(|c| c.is_empty()) { sections.push(card("gemini", "", vec![quiet("Gemini is off. It answers what TurboSuite itself cannot; add a key under Settings."), button("Add a key", act("go").of("gemini")).part()])) }
        let now = match doing {
            Doing::Listening => Some(if partly.is_empty() { "Listening…".to_string() } else { partly }),
            Doing::Starting => Some("Getting ready to listen…".into()),
            _ => None,
        };
        if let Some(now) = now { sections.push(card("now", "", vec![Part::Busy { text: now }])) }
        let lines: Vec<Part> = chat.as_array().into_iter().flatten().rev().map(|l| {
            let (you, answer) = (s(&l["you"]), if l["busy"] == true { "…".to_string() } else { s(&l["answer"]) });
            let fix = act("fix").of(l["id"].clone()).after(Ask { title: "What did you say?".into(), yes: "Do that".into(), field: Some(input("fix", "", you.clone(), Typing::Words)), ..Ask::default() });
            // something TurboSuite says by itself (a timer) has nothing of yours over it
            if you.is_empty() { Line { id: l["id"].to_string(), icon: Some(Icon::MessageCircle), title: answer, long: true, ..Line::default() }.into() }
            else { Line { id: l["id"].to_string(), icon: Some(if l["by"] == "gemini" { Icon::Sparkles } else { Icon::MessageCircle }), title: you, note: answer, long: true, act: Some(fix), ..Line::default() }.into() }
        }).collect();
        if lines.is_empty() {
            let hint = if state["wake"] == true && doing == Doing::Waiting { "Say \"Hey Turbo\", press Talk, or type above." } else { "Press Talk, or type above." };
            sections.push(section("empty", "", Set::Bare, vec![Part::Blank { icon: Icon::Mic, text: hint.into() }]));
        } else { sections.push(section("chat", "", Set::Lines, lines)) }
        let talk = match doing { Doing::Listening => button("Stop", act("quiet")).icon(Icon::Square), _ => button("Talk", act("talk")).strong().icon(Icon::Mic) };
        let find = Find { hint: "Ask or tell TurboSuite".into(), clear: "Clear".into(), text: String::new(), turn: self.turn, live: act("typing"), enter: act("send") };
        Screen { title: "TurboSuite".into(), find: Some(find), sections, foot: foot([talk.wide()]), ..Screen::default() }
    }

    fn window(&self) -> Window {
        let state = self.suite.ask("state", json!({}));
        if state["welcomed"] != true && self.deeper.is_empty() {
            let (title, sections) = self.core_page("welcome");
            return Window { key: "welcome".into(), depth: 0, tab: "welcome".into(), tabs: Tabs::none(), screen: Screen { title, sections, ..Screen::default() }, running: vec![], again: None };
        }
        let screen = match self.deeper.last() {
            Some(id) => { let (title, sections) = self.core_page(id); Screen { title, sections, back: Some(act("back")), ..Screen::default() } }
            None if self.tab == "talk" => self.talk(),
            None => { let (title, sections) = self.core_page(&self.tab); Screen { title, sections, ..Screen::default() } }
        };
        let tab = |id: &str, label: &str, icon| Tab { id: id.into(), label: label.into(), icon, count: String::new() };
        let tabs = Tabs::new(vec![tab("talk", "Talk", Icon::MessageCircle), tab("apps", "Apps", Icon::LayoutGrid)], Icon::Settings, &words());
        Window { key: self.deeper.last().unwrap_or(&self.tab).clone(), depth: self.deeper.len(), tab: self.tab.clone(), tabs, screen, running: vec![], again: None }
    }

    fn hear(&mut self, sent: Sent) {
        let suite = self.suite.clone();
        let of = s(&sent.of);
        match sent.act.as_str() {
            "tab" => { self.tab = if of.is_empty() { s(&sent.value) } else { of }; self.deeper.clear(); }
            "go" => self.deeper.push(of),
            "back" => { self.deeper.pop(); }
            "typing" => self.typed = s(&sent.value),
            "send" => if !self.typed.trim().is_empty() {
                let text = std::mem::take(&mut self.typed);
                self.turn += 1;
                let _ = suite.jobs.send(Job::Hear { text: text.trim().into(), spoken: false, also: None, woke: false });
            },
            "talk" => suite.ear.listen(&suite),
            "quiet" => suite.ear.cancel(),
            "fix" => if let (Some(id), Some(text)) = (sent.of.as_u64(), sent.fields.get("fix")) { let _ = suite.jobs.send(Job::Fix { id, text: text.clone() }); },
            "set" => self.set(&of, sent.value),
            "save" => { let value = sent.fields.get(&of).cloned().unwrap_or_else(|| s(&sent.value)); self.set(&of, json!(value.trim())); self.painter.say(say("Saved", None)); }
            "look" => self.set(&of, sent.value),
            "do" => match of.as_str() {
                "welcomed" => { suite.ask("set", json!({ "id": "welcomed", "value": true })); suite.ear.wait_for_wake(&suite, suite.ask("state", json!({}))["wake"] == true); }
                "speech" => get::speech(&suite),
                "check" => get::check(&suite, true),
                "clear" => { suite.ask("clear", json!({})); }
                "install:suite" => { let url = suite.core().releases.get("suite").map(|r| r.url.clone()); if let Some(url) = url { crate::system::browse(&url); } }
                id if id.starts_with("web:") => crate::system::browse(&id[4..]),
                id if id.starts_with("unlearn:") => { suite.ask("set", json!({ "id": id, "value": null })); }
                _ => {}
            },
            _ => {}
        }
    }

    fn set(&mut self, id: &str, value: Value) {
        let suite = self.suite.clone();
        match id {
            "do:language" => get::language(&suite, s(&value)),
            _ => {
                suite.ask("set", json!({ "id": id, "value": value }));
                match id {
                    "wake" => suite.ear.wait_for_wake(&suite, suite.ask("state", json!({}))["wake"] == true),
                    "better" => { get::look(&suite); get::speech(&suite) }
                    _ => {}
                }
            }
        }
    }
}

impl Page for View {
    fn palette(&self) -> &Palette { &self.painter.k.p }
    fn draw(&mut self, ui: &mut egui::Ui) -> Glass {
        self.dress(ui.ctx());
        if let Some(n) = self.suite.notice.lock().unwrap().take() { self.painter.say(say(n, None)); }
        let window = self.window();
        let (glass, sent) = self.painter.draw(ui, &window);
        if !sent.is_empty() {
            for s in sent { self.hear(s); }
            ui.ctx().request_repaint();
        }
        glass
    }
}
