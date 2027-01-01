//! Everything that is fetched: the speech models, another language, and whether there is a newer TurboSuite.

use crate::Suite;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

const REPO: &str = "https://raw.githubusercontent.com/TurboNZL/turbosuite-app/main";

/// Where the model at this address is put.
pub fn folder(suite: &Suite, url: &str) -> PathBuf {
    let name = url.rsplit('/').next().unwrap_or("").trim_end_matches(".zip");
    suite.dir.join("speech").join(name.chars().filter(|c| c.is_ascii_alphanumeric() || "-_.".contains(*c)).collect::<String>().trim_start_matches('.'))
}
pub fn there(suite: &Suite, url: &str) -> bool { !url.is_empty() && folder(suite, url).join("complete").exists() }

/// Tells the core which models are on this computer.
pub fn look(suite: &Suite) {
    let state = suite.ask("state", json!({}));
    let (speech, better) = (state["speech"].as_str().unwrap_or(""), state["better"].as_str().unwrap_or(""));
    suite.ask("facts", json!({ "speech_ready": there(suite, speech), "better_ready": there(suite, better) }));
}

fn agent() -> ureq::Agent { ureq::Agent::new_with_config(ureq::Agent::config_builder().timeout_connect(Some(std::time::Duration::from_secs(10))).user_agent("turbosuite").build()) }
fn text(url: &str) -> Result<String, String> { agent().get(url).call().and_then(|mut r| r.body_mut().read_to_string()).map_err(|e| e.to_string()) }

static BUSY: AtomicBool = AtomicBool::new(false);
pub fn busy() -> bool { BUSY.load(Ordering::SeqCst) }

/// One download at a time; `id` is the button it belongs to.
fn job(suite: &Arc<Suite>, id: &'static str, work: impl FnOnce(&Arc<Suite>) -> Result<(), String> + Send + 'static) {
    if BUSY.swap(true, Ordering::SeqCst) { return }
    let s = suite.clone();
    suite.ask("facts", json!({ "busy": { "id": id }, "trouble": null }));
    std::thread::spawn(move || {
        let r = work(&s);
        s.ask("facts", json!({ "busy": null, "trouble": r.err().map(|e| json!({ "id": id, "text": e })) }));
        look(&s);
        BUSY.store(false, Ordering::SeqCst);
        s.paint();
    });
}

fn percent(suite: &Suite, id: &str, n: u64) { suite.ask("facts", json!({ "busy": { "id": id, "percent": n } })); suite.paint(); }

/// Fetches a zip and unpacks it; it only counts once all of it is there and is what it should be.
fn model(suite: &Arc<Suite>, id: &str, url: &str, sha256: &str, mb: u64) -> Result<(), String> {
    if url.is_empty() || there(suite, url) { return Ok(()) }
    if !url.starts_with("https://") { return Err("That address is not safe to fetch".into()) }
    let to = folder(suite, url);
    let (zip, part) = (to.with_extension("download"), to.with_extension("part"));
    std::fs::create_dir_all(to.parent().unwrap()).map_err(|e| e.to_string())?;
    let r = (|| {
        let mut answer = agent().get(url).call().map_err(|e| format!("Could not download: {e}"))?;
        let total = answer.headers().get("content-length").and_then(|v| v.to_str().ok()?.parse::<u64>().ok()).unwrap_or(mb * 1_000_000).max(1);
        let mut from = answer.body_mut().with_config().limit(2_000_000_000).reader();
        let mut file = std::fs::File::create(&zip).map_err(|e| e.to_string())?;
        let (mut sum, mut piece, mut got, mut told) = (Sha256::new(), vec![0u8; 1 << 16], 0u64, 0);
        loop {
            let n = from.read(&mut piece).map_err(|e| format!("The download broke off: {e}"))?;
            if n == 0 { break }
            file.write_all(&piece[..n]).map_err(|e| e.to_string())?;
            sum.update(&piece[..n]);
            got += n as u64;
            let now = (got * 100 / total).min(100);
            if now != told { told = now; percent(suite, id, now) }
        }
        let sum: String = sum.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if !sha256.is_empty() && sum != sha256 { return Err("The download is not what it should be".into()) }
        unpack(&zip, &part)?;
        std::fs::write(part.join("complete"), "").map_err(|e| e.to_string())?;
        let _ = std::fs::remove_dir_all(&to);
        std::fs::rename(&part, &to).map_err(|e| e.to_string())
    })();
    let _ = std::fs::remove_file(&zip);
    let _ = std::fs::remove_dir_all(&part);
    r
}

/// Without the folder that everything in it may be wrapped in, and nothing outside `to`.
fn unpack(zip: &Path, to: &Path) -> Result<(), String> {
    let bad = |e: zip::result::ZipError| format!("The download cannot be opened: {e}");
    let mut all = zip::ZipArchive::new(std::fs::File::open(zip).map_err(|e| e.to_string())?).map_err(bad)?;
    let names: Vec<PathBuf> = (0..all.len()).filter_map(|i| all.by_index(i).ok().and_then(|f| f.enclosed_name())).collect();
    let top = names.first().and_then(|n| n.components().next()).map(|c| PathBuf::from(c.as_os_str())).filter(|t| names.iter().all(|n| n.starts_with(t) && (n != t || n.extension().is_none() || names.len() > 1)));
    let _ = std::fs::remove_dir_all(to);
    std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for i in 0..all.len() {
        let mut f = all.by_index(i).map_err(bad)?;
        let Some(name) = f.enclosed_name() else { continue };
        let name = top.as_ref().and_then(|t| name.strip_prefix(t).ok()).unwrap_or(&name).to_path_buf();
        let path = to.join(name);
        if f.is_dir() { std::fs::create_dir_all(&path).map_err(|e| e.to_string())?; continue }
        std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
        std::io::copy(&mut f, &mut std::fs::File::create(&path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn models(suite: &Arc<Suite>, id: &str) -> Result<(), String> {
    let (state, pack) = { let c = suite.core(); (c.pack.speech.clone(), c.better().cloned()) };
    model(suite, id, &state.url, &state.sha256, state.mb.into())?;
    if let Some(b) = pack { model(suite, id, &b.url, &b.sha256, b.mb.into())? }
    suite.ear.reload(suite);
    Ok(())
}

pub fn speech(suite: &Arc<Suite>) { job(suite, "speech", |s| models(s, "speech")) }

pub fn language(suite: &Arc<Suite>, code: String) {
    job(suite, "language", move |s| {
        if !code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') { return Err("There is no such language".into()) }
        if !s.core().has_pack(&code) {
            let pack = text(&format!("{REPO}/packs/{code}.json")).map_err(|e| format!("Could not download: {e}"))?;
            if let Some(e) = s.ask("pack", json!({ "code": code, "json": pack }))["error"].as_str() { return Err(e.into()) }
        }
        s.ask("set", json!({ "id": "language", "value": code }));
        models(s, "language")
    })
}

/// `asked`: the person pressed the button, so trouble is told.
pub fn check(suite: &Arc<Suite>, asked: bool) {
    job(suite, "check", move |s| {
        let r = text("https://api.github.com/repos/TurboNZL/turbosuite-app/releases/latest").and_then(|t| serde_json::from_str::<Value>(&t).map_err(|e| e.to_string()));
        match r {
            Ok(json) => { let a = s.core().ask("release", &json!({ "id": "suite", "json": json })); if asked && (a["error"].is_string() || s.core().update("suite").is_none()) { s.tell("This is the newest version.") } Ok(()) }
            Err(_) if !asked => Ok(()),
            Err(e) => Err(format!("Could not look: {e}")),
        }
    })
}
