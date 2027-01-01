//! TurboSuite on a Linux computer. The core decides, as on the phone; this opens the window, listens, speaks and does what the core says.

mod assistant;
mod ear;
mod get;
mod system;
mod view;

use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use turbosuite_core::Core;

pub const VERSION: &str = match option_env!("TURBOSUITE_VERSION") { Some(v) => v, None => "0.0.0" };

/// What every thread has in hand.
pub struct Suite {
    pub dir: PathBuf,
    core: Mutex<Core>,
    ctx: Mutex<Option<egui::Context>>,
    /// one sentence at a time, in the order they were said
    pub jobs: mpsc::Sender<assistant::Job>,
    pub ear: ear::Ear,
    pub mouth: system::Mouth,
    /// said once, over the page
    pub notice: Mutex<Option<String>>,
}

impl Suite {
    fn new(dir: PathBuf, jobs: mpsc::Sender<assistant::Job>) -> Suite {
        let mut core = Core::open(&dir);
        core.ask("facts", &json!({ "desktop": true, "version": VERSION, "mic": true, "overlay": true, "notify": true }));
        Suite { dir, core: Mutex::new(core), ctx: Mutex::new(None), jobs, ear: ear::Ear::default(), mouth: system::Mouth::default(), notice: Mutex::new(None) }
    }
    fn core(&self) -> MutexGuard<'_, Core> { self.core.lock().unwrap_or_else(|e| e.into_inner()) }
    pub fn ask(&self, op: &str, q: Value) -> Value {
        let a = self.core().ask(op, &q);
        if let Some(e) = a["error"].as_str() { eprintln!("turbosuite: {op}: {e}") }
        a
    }
    /// Something on the screen has changed.
    pub fn paint(&self) { if let Some(c) = self.ctx.lock().unwrap().as_ref() { c.request_repaint() } }
    pub fn tell(&self, text: impl Into<String>) { *self.notice.lock().unwrap() = Some(text.into()); self.paint() }
}

fn data() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share")).join("turbosuite")
}

/// Downloads what is missing, listens for one sentence and prints what was made of it.
fn try_hearing(suite: &Arc<Suite>, wake: bool) -> bool {
    suite.ask("set", json!({ "id": "welcomed", "value": true }));
    get::speech(suite);
    let patience = |seconds: u64, done: &dyn Fn() -> bool| { let end = std::time::Instant::now() + std::time::Duration::from_secs(seconds); while !done() { if std::time::Instant::now() > end { return false } std::thread::sleep(std::time::Duration::from_millis(200)) } true };
    let got = patience(900, &|| !get::busy());
    let state = suite.ask("state", json!({}));
    let ready = ["speech", "better"].iter().all(|k| get::there(suite, state[k].as_str().unwrap_or("")));
    if !got || !ready { eprintln!("turbosuite: the speech download did not finish: {:?}", suite.notice.lock().unwrap()); return false }
    suite.ask("clear", json!({}));
    if wake { suite.ear.wait_for_wake(suite, true) } else { suite.ear.listen(suite) }
    let heard = patience(60, &|| suite.ask("chat", json!({})).as_array().is_some_and(|c| c.iter().any(|l| l["busy"] != true && l["answer"].as_str().is_some_and(|a| !a.is_empty()))));
    println!("{}", suite.ask("chat", json!({})));
    if let Some(n) = suite.notice.lock().unwrap().as_ref() { eprintln!("turbosuite: {n}") }
    suite.ear.close();
    heard
}

fn main() {
    let dir = data();
    if let Err(e) = std::fs::create_dir_all(&dir) { eprintln!("turbosuite: {}: {e}", dir.display()); std::process::exit(1) }
    let (jobs, rest) = mpsc::channel();
    let suite = Arc::new(Suite::new(dir, jobs));
    get::look(&suite);
    suite.ask("installed", json!({ "names": system::apps() }));
    let args: Vec<String> = std::env::args().skip(1).collect();
    // a picture of a page without a window, for looking at it: turbosuite --shot FILE [PAGE]
    if args.first().is_some_and(|a| a == "--shot") {
        let (file, page) = (args.get(1).cloned().unwrap_or("turbosuite.png".into()), args.get(2).cloned().unwrap_or("talk".into()));
        for said in args.iter().skip(3) { assistant::hear(&suite, said, false, None, false) }
        let mut shot = turbo_egui::shot::Shot::new([520.0, 860.0], 1.5, |ctx| view::View::new(ctx, suite.clone(), &page));
        shot.run(1.5);
        shot.png(&file);
        return;
    }
    assistant::start(&suite, rest);
    // listening without a window, to try the microphone and by the build: turbosuite --hear [wake]
    if args.first().is_some_and(|a| a == "--hear") { std::process::exit(if try_hearing(&suite, args.get(1).is_some_and(|a| a == "wake")) { 0 } else { 1 }) }
    let s = suite.clone();
    turbo_egui::window::run("TurboSuite", move |ctx| {
        *s.ctx.lock().unwrap() = Some(ctx.clone());
        s.ear.wait_for_wake(&s, s.ask("state", json!({}))["wake"] == true);
        get::check(&s, false);
        view::View::new(ctx, s.clone(), "talk")
    });
    suite.mouth.hush();
    suite.ear.close();
}
