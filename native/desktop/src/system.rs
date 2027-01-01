//! What the computer does for TurboSuite: its clock, its apps, its browser and its voice.

use crate::Suite;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
/// The computer's own clock, in its own time zone.
pub fn date(format: &str) -> String { Command::new("date").arg(format).env("LC_TIME", "C").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default() }

fn quiet(c: &mut Command) -> &mut Command { c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()) }
/// Starts something and collects it when it ends, so that none is left over.
fn start(c: &mut Command) -> bool { match quiet(c).spawn() { Ok(mut child) => { std::thread::spawn(move || child.wait()); true } Err(_) => false } }

/// Only web addresses are ever handed to the computer.
pub fn browse_ok(url: &str) -> bool { url.starts_with("https://") && start(Command::new("xdg-open").arg(url)) }
pub fn browse(url: &str) { browse_ok(url); }
pub fn encode(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }

/// The apps in the computer's menu, as (name, its .desktop file).
pub fn apps() -> Vec<(String, String)> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let mut dirs = vec![home.join(".local/share"), home.join(".local/share/flatpak/exports/share")];
    dirs.extend(std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into()).split(':').map(PathBuf::from));
    dirs.extend(["/var/lib/flatpak/exports/share", "/var/lib/snapd/desktop"].map(PathBuf::from));
    let mut all: Vec<(String, String)> = vec![];
    for file in dirs.iter().filter_map(|d| std::fs::read_dir(d.join("applications")).ok()).flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "desktop")) {
        let Ok(text) = std::fs::read_to_string(&file) else { continue };
        if let Some(name) = name_of(&text) && !all.iter().any(|a| a.0 == name) { all.push((name, file.to_string_lossy().into_owned())) }
    }
    all
}
/// The name in the menu; none for what the menu does not show.
fn name_of(text: &str) -> Option<String> {
    let main: Vec<&str> = text.lines().skip_while(|l| l.trim() != "[Desktop Entry]").skip(1).take_while(|l| !l.starts_with('[')).collect();
    if main.iter().any(|l| matches!(l.trim(), "NoDisplay=true" | "Hidden=true")) || !main.contains(&"Type=Application") { return None }
    main.iter().find_map(|l| l.strip_prefix("Name=")).map(str::to_string)
}
pub fn open(file: &str) -> bool { file.ends_with(".desktop") && start(Command::new("gio").arg("launch").arg(file)) }

/// The voice: the computer's own speech program.
#[derive(Default)]
pub struct Mouth { child: Mutex<Option<Child>> }
impl Mouth {
    /// `back`: it was a question, so listen for the answer once it has been asked.
    pub fn say(&self, suite: &Arc<Suite>, text: &str, back: bool) {
        self.hush();
        if text.is_empty() { return }
        let language = suite.ask("state", serde_json::json!({}))["language"].as_str().unwrap_or("en").to_string();
        let child = quiet(Command::new("spd-say").args(["--wait", "--application-name", "TurboSuite", "-l", &language, "--"]).arg(text)).spawn()
            .or_else(|_| quiet(Command::new("espeak-ng").args(["-v", &language, "--"]).arg(text)).spawn());
        let Ok(child) = child else { suite.tell("There is no speech program. Install speech-dispatcher to hear answers."); return };
        let id = child.id();
        *self.child.lock().unwrap() = Some(child);
        let s = suite.clone();
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(std::time::Duration::from_millis(100));
                let mut held = s.mouth.child.lock().unwrap();
                match held.as_mut() {
                    Some(c) if c.id() == id => if c.try_wait().map_or(true, |x| x.is_some()) { *held = None; break },
                    _ => return, // hushed, or saying something else
                }
            }
            if back { s.ear.listen(&s) }
        });
    }
    pub fn talking(&self) -> bool { self.child.lock().unwrap().is_some() }
    pub fn hush(&self) {
        if let Some(mut c) = self.child.lock().unwrap().take() {
            let _ = c.kill();
            let _ = c.wait();
            // the program that speaks is another one: it has to be told as well
            start(Command::new("spd-say").arg("-C"));
        }
    }
}

#[cfg(test)]
mod tests {
    #[test] fn menu_names() {
        assert_eq!(super::name_of("[Desktop Entry]\nType=Application\nName=Files\nName[de]=Dateien\n[Desktop Action new]\nName=New Window").as_deref(), Some("Files"));
        assert_eq!(super::name_of("[Desktop Entry]\nType=Application\nName=Hidden\nNoDisplay=true"), None);
    }
    #[test] fn encodes() { assert_eq!(super::encode("Queen St & 5"), "Queen%20St%20%26%205") }
}
