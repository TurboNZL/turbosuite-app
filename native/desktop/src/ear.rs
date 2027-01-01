//! The microphone. A small recogniser waits for the wake phrase; what follows is written down by a second, and read once more by a better one.
//! Nothing is sent anywhere: both run on this computer. The microphone is only open while waiting for the phrase or listening.

use crate::{Suite, assistant::Job, get};
use serde_json::{Value, json};
use sherpa_onnx::{OfflineRecognizer, OfflineRecognizerConfig};
use std::collections::VecDeque;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, atomic::{AtomicU32, AtomicU64, Ordering}};

const RATE: f32 = 16000.0;
const PIECE: usize = 1600;
const NEED: u32 = 3;
const SURE: f64 = 0.6;
const KEEP: usize = 17;
const CARRY: usize = 4;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Doing { #[default] Off, Starting, Waiting, Listening }

#[derive(Default)]
pub struct Ear {
    /// changes when what is wanted changes: a running thread with an older number stops
    turn: AtomicU64,
    wake: AtomicU32,
    now: Mutex<(Doing, String)>,
    mic: Mutex<Option<Child>>,
    models: Mutex<Option<Arc<Models>>>,
}

struct Models { small: vosk::Model, better: Option<OfflineRecognizer>, lib: Arc<vosk::Lib> }

impl Ear {
    pub fn now(&self) -> (Doing, String) { self.now.lock().unwrap().clone() }
    fn show(&self, suite: &Suite, doing: Doing, partly: &str) {
        let mut now = self.now.lock().unwrap();
        if now.0 != doing || now.1 != partly { *now = (doing, partly.into()); drop(now); suite.paint() }
    }
    /// Starts over: waiting for the phrase if that is wanted, or listening at once.
    fn run(&self, suite: &Arc<Suite>, listening: bool) {
        let turn = self.turn.fetch_add(1, Ordering::SeqCst) + 1;
        self.close();
        self.show(suite, if listening { Doing::Starting } else { Doing::Off }, "");
        if !listening && self.wake.load(Ordering::SeqCst) == 0 { return }
        let s = suite.clone();
        std::thread::spawn(move || {
            if let Err(e) = work(&s, turn, listening) && s.ear.turn.load(Ordering::SeqCst) == turn {
                s.ear.close();
                s.ear.show(&s, Doing::Off, "");
                s.tell(e)
            }
        });
    }
    pub fn wait_for_wake(&self, suite: &Arc<Suite>, on: bool) {
        self.wake.store((on && suite.ask("state", json!({}))["welcomed"] == true) as u32, Ordering::SeqCst);
        // quietly: without the speech download there is nothing to wait with, and the Speech page says so
        if on && ready(suite) { self.run(suite, false) } else if !on { self.stop(suite) }
    }
    pub fn listen(&self, suite: &Arc<Suite>) {
        if !ready(suite) { suite.tell("Download the speech recognition first, under Settings, Voice."); return }
        suite.mouth.hush();
        self.run(suite, true)
    }
    /// Gives up on the sentence, and goes back to waiting.
    pub fn cancel(&self) { self.turn.fetch_add(1 << 32, Ordering::SeqCst); }
    fn stop(&self, suite: &Suite) { self.turn.fetch_add(1, Ordering::SeqCst); self.close(); self.show(suite, Doing::Off, "") }
    pub fn close(&self) { if let Some(mut c) = self.mic.lock().unwrap().take() { let _ = c.kill(); let _ = c.wait(); } }
    /// Another language or model: load again when next used.
    pub fn reload(&self, suite: &Arc<Suite>) {
        self.stop(suite);
        *self.models.lock().unwrap() = None;
        let on = self.wake.load(Ordering::SeqCst) != 0 || suite.ask("state", json!({}))["wake"] == true;
        get::look(suite);
        self.wait_for_wake(suite, on)
    }
    /// A short note: it did not catch that, or a timer is done.
    pub fn beep(&self, _suite: &Suite) {
        let tone: Vec<u8> = (0..2400).flat_map(|i| (((i as f32 / RATE * 880.0 * std::f32::consts::TAU).sin() * 5000.0) as i16).to_le_bytes()).collect();
        std::thread::spawn(move || {
            let Ok(mut play) = Command::new("paplay").args(["--raw", "--rate=16000", "--channels=1", "--format=s16le"]).stdin(Stdio::piped()).stderr(Stdio::null()).spawn()
                .or_else(|_| Command::new("aplay").args(["-q", "-r", "16000", "-f", "S16_LE", "-c", "1"]).stdin(Stdio::piped()).stderr(Stdio::null()).spawn()) else { return };
            if let Some(mut to) = play.stdin.take() { let _ = std::io::Write::write_all(&mut to, &tone); }
            let _ = play.wait();
        });
    }
}

fn ready(suite: &Suite) -> bool {
    let url = suite.core().pack.speech.url.clone();
    get::there(suite, &url)
}

/// Whichever of the computer's recording programs there is, giving raw 16 kHz mono.
fn microphone() -> Result<Child, String> {
    let tries: [(&str, &[&str]); 3] = [
        ("parec", &["--raw", "--rate=16000", "--channels=1", "--format=s16le", "--latency-msec=60", "--client-name=TurboSuite"]),
        ("pw-record", &["--rate=16000", "--channels=1", "--format=s16", "-"]),
        ("arecord", &["-q", "-t", "raw", "-r", "16000", "-f", "S16_LE", "-c", "1"]),
    ];
    tries.iter().find_map(|(p, a)| Command::new(p).args(*a).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok())
        .ok_or_else(|| "There is no recording program. Install pulseaudio-utils.".into())
}

fn models(suite: &Suite) -> Result<Arc<Models>, String> {
    let mut held = suite.ear.models.lock().unwrap();
    if let Some(m) = held.as_ref() { return Ok(m.clone()) }
    let lib = vosk::Lib::open()?;
    let (speech, better) = { let c = suite.core(); (c.pack.speech.url.clone(), c.better().map(|b| b.url.clone())) };
    let small = vosk::Model::load(&lib, &get::folder(suite, &speech))?;
    let better = better.filter(|u| get::there(suite, u)).and_then(|u| sharp(&get::folder(suite, &u)));
    let m = Arc::new(Models { small, better, lib });
    *held = Some(m.clone());
    Ok(m)
}

/// The better recogniser, which only reads a sentence that has been finished.
fn sharp(dir: &Path) -> Option<OfflineRecognizer> {
    let f = |n: &str| Some(dir.join(n).to_string_lossy().into_owned());
    let mut c = OfflineRecognizerConfig::default();
    c.model_config.tokens = f("tokens.txt");
    c.model_config.num_threads = 4;
    if dir.join("model.int8.onnx").exists() { c.model_config.nemo_ctc.model = f("model.int8.onnx") } else {
        c.model_config.transducer.encoder = f("encoder.int8.onnx");
        c.model_config.transducer.decoder = f("decoder.int8.onnx");
        c.model_config.transducer.joiner = f("joiner.int8.onnx");
        c.model_config.model_type = Some("nemo_transducer".into());
    }
    OfflineRecognizer::create(&c)
}

fn second_reading(better: &OfflineRecognizer, heard: &[i16]) -> Option<String> {
    let stream = better.create_stream();
    let samples: Vec<f32> = heard.iter().map(|s| *s as f32 / 32768.0).collect();
    stream.accept_waveform(RATE as i32, &samples);
    better.decode(&stream);
    stream.get_result().map(|r| r.text.trim().to_string()).filter(|t| !t.is_empty())
}

/// The phrase is there and every word of it was sure.
fn confirmed(result: &Value, phrase: &str) -> bool {
    let words = result["result"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let want: Vec<&str> = phrase.split_whitespace().collect();
    !want.is_empty() && words.windows(want.len()).any(|w| w.iter().zip(&want).all(|(w, p)| w["word"] == **p && w["conf"].as_f64().unwrap_or(0.0) >= SURE))
}

fn work(suite: &Arc<Suite>, turn: u64, asked: bool) -> Result<(), String> {
    let ear = &suite.ear;
    let models = models(suite)?;
    let current = || ear.turn.load(Ordering::SeqCst) & 0xffff_ffff == turn & 0xffff_ffff;
    if !current() { return Ok(()) }
    let state = suite.ask("state", json!({}));
    let phrase = state["wake_phrase"].as_str().unwrap_or("").to_string();
    let words = state["wake_words"].to_string();
    let gain = state["gain"].as_f64().unwrap_or(1.0) as f32;
    let mut waiter = vosk::Recogniser::new(&models.lib, &models.small, Some(&words))?;
    let mut free = vosk::Recogniser::new(&models.lib, &models.small, None)?;
    let mut mic = microphone()?;
    let mut from = mic.stdout.take().ok_or("The microphone gave nothing")?;
    {
        let mut held = ear.mic.lock().unwrap();
        if !current() { let _ = mic.kill(); let _ = mic.wait(); return Ok(()) }
        *held = Some(mic);
    }
    let mut cancelled = ear.turn.load(Ordering::SeqCst) >> 32;
    let (mut listening, mut woke) = (asked, false);
    let (mut seen, mut skip, mut quiet) = (0, 0u32, 0u32);
    let mut kept: VecDeque<Vec<i16>> = VecDeque::new();
    let mut heard: Vec<i16> = vec![];
    let mut bytes = [0u8; PIECE * 2];
    ear.show(suite, if listening { Doing::Listening } else { Doing::Waiting }, "");
    loop {
        if from.read_exact(&mut bytes).is_err() { return if current() { Err("The microphone stopped. Is one plugged in and allowed?".into()) } else { Ok(()) } }
        if !current() { return Ok(()) }
        let c = ear.turn.load(Ordering::SeqCst) >> 32;
        let gave_up = c != cancelled;
        cancelled = c;
        let piece: Vec<i16> = bytes.chunks_exact(2).map(|b| (i16::from_le_bytes([b[0], b[1]]) as f32 * gain).clamp(-32768.0, 32767.0) as i16).collect();
        if skip > 0 { skip -= 1; continue }
        let mut done: Option<String> = None;
        if !listening {
            // it must not wake to its own voice
            if suite.mouth.talking() { waiter.reset(); kept.clear(); seen = 0; continue }
            kept.push_back(piece.clone());
            while kept.len() > KEEP { kept.pop_front(); }
            let found = if waiter.take(&piece) { confirmed(&waiter.result(), &phrase) } else {
                seen = if !phrase.is_empty() && waiter.partial().ends_with(&phrase) { seen + 1 } else { 0 };
                seen >= NEED && confirmed(&waiter.finish(), &phrase)
            };
            if found {
                (listening, woke, seen, quiet) = (true, true, 0, 0);
                // the start of what is being asked may already have been said
                heard = kept.drain(..).flatten().collect();
                for p in heard[heard.len().saturating_sub(CARRY * PIECE)..].chunks(PIECE) { free.take(p); }
                waiter.reset();
                ear.show(suite, Doing::Listening, "");
            }
            continue;
        }
        heard.extend_from_slice(&piece);
        if free.take(&piece) { done = free.result()["text"].as_str().map(str::to_string) } else {
            let partly = free.partial();
            if partly.is_empty() { quiet += 1 } else { quiet = 0 }
            ear.show(suite, Doing::Listening, &partly);
        }
        let mut said = done.filter(|t| !t.is_empty() && *t != phrase);
        if said.is_none() && quiet <= 60 && !gave_up { continue }
        if let Some(text) = said.take() {
            let better = models.better.as_ref().and_then(|b| second_reading(b, &heard));
            let (text, also) = match better { Some(b) => (b, Some(text)), None => (text, None) };
            let _ = suite.jobs.send(Job::Hear { text, spoken: true, also, woke });
        } else if !gave_up {
            ear.beep(suite);
            skip = 2;
        }
        free.reset();
        heard.clear();
        (listening, woke, quiet) = (false, false, 0);
        if ear.wake.load(Ordering::SeqCst) == 0 {
            ear.close();
            ear.show(suite, Doing::Off, "");
            return Ok(());
        }
        ear.show(suite, Doing::Waiting, "");
    }
}

/// Vosk, loaded from its library as the program runs.
mod vosk {
    use super::*;
    use libloading::Library;

    type Handle = *mut c_void;
    pub struct Lib {
        model_new: unsafe extern "C" fn(*const c_char) -> Handle,
        model_free: unsafe extern "C" fn(Handle),
        new: unsafe extern "C" fn(Handle, f32) -> Handle,
        new_grm: unsafe extern "C" fn(Handle, f32, *const c_char) -> Handle,
        words: unsafe extern "C" fn(Handle, c_int),
        accept: unsafe extern "C" fn(Handle, *const i16, c_int) -> c_int,
        result: unsafe extern "C" fn(Handle) -> *const c_char,
        partial: unsafe extern "C" fn(Handle) -> *const c_char,
        finish: unsafe extern "C" fn(Handle) -> *const c_char,
        reset: unsafe extern "C" fn(Handle),
        free: unsafe extern "C" fn(Handle),
        _lib: Library,
    }

    impl Lib {
        /// Beside the program, where the package puts it, or wherever TURBOSUITE_VOSK says.
        pub fn open() -> Result<Arc<Lib>, String> {
            let mut places: Vec<std::path::PathBuf> = std::env::var_os("TURBOSUITE_VOSK").map(Into::into).into_iter().collect();
            if let Ok(exe) = std::env::current_exe() && let Some(dir) = exe.parent() { places.extend([dir.join("libvosk.so"), dir.join("../lib/turbosuite/libvosk.so")]) }
            places.push("libvosk.so".into());
            let mut why = String::new();
            for p in places {
                // SAFETY: the library is the one shipped with the program, and the signatures are those of vosk_api.h
                match unsafe { Lib::from(&p) } { Ok(l) => return Ok(Arc::new(l)), Err(e) => why = e.to_string() }
            }
            Err(format!("Speech recognition could not be loaded: {why}"))
        }
        unsafe fn from(path: &Path) -> Result<Lib, libloading::Error> {
            unsafe {
                let lib = Library::new(path)?;
                let level: libloading::Symbol<unsafe extern "C" fn(c_int)> = lib.get(b"vosk_set_log_level\0")?;
                level(-1);
                macro_rules! get { ($n:literal) => { *lib.get(concat!($n, "\0").as_bytes())? } }
                Ok(Lib {
                    model_new: get!("vosk_model_new"), model_free: get!("vosk_model_free"), new: get!("vosk_recognizer_new"), new_grm: get!("vosk_recognizer_new_grm"),
                    words: get!("vosk_recognizer_set_words"), accept: get!("vosk_recognizer_accept_waveform_s"), result: get!("vosk_recognizer_result"),
                    partial: get!("vosk_recognizer_partial_result"), finish: get!("vosk_recognizer_final_result"), reset: get!("vosk_recognizer_reset"), free: get!("vosk_recognizer_free"),
                    _lib: lib,
                })
            }
        }
    }

    pub struct Model { at: Handle, lib: Arc<Lib> }
    // SAFETY: a Vosk model is only read once made, and may be shared between threads
    unsafe impl Send for Model {}
    unsafe impl Sync for Model {}
    impl Model {
        pub fn load(lib: &Arc<Lib>, dir: &Path) -> Result<Model, String> {
            let path = CString::new(dir.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
            let at = unsafe { (lib.model_new)(path.as_ptr()) };
            if at.is_null() { return Err("The speech download is not complete; download it again.".into()) }
            Ok(Model { at, lib: lib.clone() })
        }
    }
    impl Drop for Model { fn drop(&mut self) { unsafe { (self.lib.model_free)(self.at) } } }

    pub struct Recogniser { at: Handle, lib: Arc<Lib> }
    impl Recogniser {
        /// With a grammar (a JSON list of words) it can only hear those.
        pub fn new(lib: &Arc<Lib>, model: &Model, grammar: Option<&str>) -> Result<Recogniser, String> {
            let at = unsafe { match grammar {
                Some(g) => { let g = CString::new(g).map_err(|e| e.to_string())?; (lib.new_grm)(model.at, RATE, g.as_ptr()) }
                None => (lib.new)(model.at, RATE),
            } };
            if at.is_null() { return Err("Speech recognition could not start".into()) }
            unsafe { (lib.words)(at, 1) }
            Ok(Recogniser { at, lib: lib.clone() })
        }
        /// True when a sentence has ended.
        pub fn take(&mut self, piece: &[i16]) -> bool { unsafe { (self.lib.accept)(self.at, piece.as_ptr(), piece.len() as c_int) == 1 } }
        fn read(&mut self, f: unsafe extern "C" fn(Handle) -> *const c_char) -> Value {
            let s = unsafe { f(self.at) };
            if s.is_null() { return Value::Null }
            serde_json::from_slice(unsafe { CStr::from_ptr(s) }.to_bytes()).unwrap_or(Value::Null)
        }
        pub fn result(&mut self) -> Value { let f = self.lib.result; self.read(f) }
        pub fn finish(&mut self) -> Value { let f = self.lib.finish; self.read(f) }
        pub fn partial(&mut self) -> String { let f = self.lib.partial; self.read(f)["partial"].as_str().unwrap_or("").to_string() }
        pub fn reset(&mut self) { unsafe { (self.lib.reset)(self.at) } }
    }
    impl Drop for Recogniser { fn drop(&mut self) { unsafe { (self.lib.free)(self.at) } } }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    #[test] fn wake_needs_every_word_sure() {
        let r = |a: f64, b: f64| json!({ "result": [{ "word": "hey", "conf": a }, { "word": "turbo", "conf": b }] });
        assert!(super::confirmed(&r(0.9, 0.8), "hey turbo"));
        assert!(!super::confirmed(&r(0.9, 0.3), "hey turbo"));
        assert!(!super::confirmed(&r(0.9, 0.9), ""));
    }
}
