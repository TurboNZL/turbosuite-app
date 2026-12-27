#!/usr/bin/env python3
"""Uses the app on a running emulator as a person would. First it is given the settings of TurboDroid Auto, the app it replaces."""
import os, re, subprocess, sys, time, xml.etree.ElementTree as ET
APP = "turbonzl.turbodroidauto.android"
os.makedirs("shots", exist_ok=True)

def adb(*a, check=True, **k): return subprocess.run(["adb", *a], check=check, capture_output=True, **k).stdout
def sh(c, check=True): return adb("shell", c, check=check).decode(errors="replace")
def crash(where):
    log = subprocess.run(["adb", "logcat", "-d", "-b", "crash"], capture_output=True, text=True).stdout
    if APP in log or "turbonzl.suite" in log: sys.exit(f"CRASH before or at {where}\n" + "\n".join(log.splitlines()[:60]))
def shot(name): crash(name); open(f"shots/{name}.png", "wb").write(adb("exec-out", "screencap", "-p"))
def nodes():
    for _ in range(6):
        try:
            sh("uiautomator dump /sdcard/ui.xml")
            seen = list(ET.fromstring(adb("exec-out", "cat", "/sdcard/ui.xml")).iter("node"))
            wait = [n for n in seen if n.get("text") == "Wait"]
            if wait and any("isn't responding" in n.get("text", "") for n in seen): tap(wait[0]); time.sleep(5); continue
            return seen
        except (subprocess.CalledProcessError, ET.ParseError): time.sleep(2)
    return []
def box(n): return list(map(int, re.findall(r"\d+", n.get("bounds"))))
def tap(n): x1, y1, x2, y2 = box(n); sh(f"input tap {(x1 + x2) // 2} {(y1 + y2) // 2}")
def find(label, tries=12, scroll=False):
    for i in range(tries):
        for n in nodes():
            if label in (n.get("text") or "") or label in (n.get("content-desc") or ""):
                if box(n)[3] < 2330 or not scroll: return n
        crash(f"looking for {label}")
        if scroll: sh("input swipe 540 1500 540 900 300")
        time.sleep(1.5)
    shot("missing"); print("On the screen:", [n.get("text") or n.get("content-desc") for n in nodes() if n.get("text") or n.get("content-desc")])
    sys.exit(f"not there: {label}")
def press(label, **k): tap(find(label, **k)); time.sleep(1.5); crash(label)
def ask(text, answer):
    press("Ask or tell it something"); sh("input text '" + text.replace(" ", "%s") + "'"); press("Send"); find(answer, tries=20); print("ok ", text, "->", answer)

apk = "out/emulator.apk"
adb("install", "-r", "out/keep.apk"); adb("install", "-r", apk)
# what the old app left behind (the address is Auckland's Sky Tower)
import struct
bits = lambda d: struct.unpack(">q", struct.pack(">d", d))[0]
def prefs(name, body):
    subprocess.run(["adb", "shell", f"run-as {APP} sh -c 'mkdir -p shared_prefs && cat > shared_prefs/{name}.xml'"], input=f"<?xml version='1.0' encoding='utf-8' standalone='yes' ?>\n<map>{body}</map>".encode(), check=True)
prefs("skill_settings_gemini", '<string name="api_key">not-a-real-key</string>')
prefs("skill_settings_navigation", f'<string name="home_text">Sky Tower</string><string name="home_label">Sky Tower, Auckland</string><long name="home_lat" value="{bits(-36.8485)}" /><long name="home_lon" value="{bits(174.7622)}" />')

sh(f"am start -W -n {APP}/turbonzl.suite.ui.MainActivity")
find("Welcome to TurboSuite", tries=30); time.sleep(3); shot("01-welcome")
press("Download"); find("Download", tries=1)
for _ in range(80):
    if not any("MB, once" in (n.get("text") or "") or "Downloading" in (n.get("text") or "") for n in nodes()): break
    time.sleep(3)
else: shot("missing"); sys.exit("the speech model did not come")
print("ok  speech model"); shot("02-downloaded")
for p in ("RECORD_AUDIO", "POST_NOTIFICATIONS"): sh(f"pm grant {APP} android.permission.{p}")
sh(f"appops set {APP} SYSTEM_ALERT_WINDOW allow")
sh("input keyevent HOME"); time.sleep(1); sh(f"am start -W -n {APP}/turbonzl.suite.ui.MainActivity"); time.sleep(4)
find("Found: Sky Tower, Auckland", tries=14, scroll=True); print("ok  the old home address"); shot("03-moved-in")
press("Start", scroll=True); find("Hey Turbo", tries=20); time.sleep(3); shot("04-talk")
assert "ListenService" in sh(f"dumpsys activity services {APP}"), "it is not listening for the wake word"; print("ok  listening in the background")
def sees(what, tries=30):
    for _ in range(tries):
        log = subprocess.run(["adb", "logcat", "-d", "-s", "TurboSuite"], capture_output=True, text=True).stdout
        m = re.search(what, log)
        if m: return m
        crash(what); time.sleep(1)
    shot("missing"); sys.exit(f"not in the log: {what}\n{log[-3000:]}")
# a New Zealand voice says it: the wake word, then the sentence in the same breath, read by both models
subprocess.run(["adb", "shell", f"run-as {APP} sh -c 'cat > files/test.tmp && mv files/test.tmp files/test.pcm'"], input=open("apps/android/ci/hey-turbo.pcm", "rb").read(), check=True)
m = sees(r'heard "(.*)", read again as "(.*)" in (\d+) ms'); print("ok  it woke up and heard", m.groups()); find("It's ", tries=20); shot("05-heard")
ask("what time is it", "It's ")
for _ in range(4): ask("what day is it", "It's ")
# with the keyboard up, the newest answer has to be above the field
tap(find("Ask or tell it something")); time.sleep(2); shot("05-keyboard")
seen = nodes(); low = max(box(n)[3] for n in seen if (n.get("text") or "").startswith("It's ")); field = min(box(n)[1] for n in seen if "Ask or tell it something" in (n.get("content-desc") or ""))
assert low <= field, f"the newest answer ends at {low}, the field begins at {field}"; print("ok  the newest answer stays in sight above the keyboard"); sh("input keyevent BACK")
ask("set a timer for fifteen seconds", "Timer set for 15 seconds")
ask("why is the sky blue", "Gemini did not answer"); find("does not accept the key"); print("ok  the old Gemini key was used")
find("Your timer is done", tries=20); print("ok  the timer rang"); shot("05-answers")
press("Apps"); find("TurboKeep"); time.sleep(1); shot("06-apps")
press("TurboKeep"); time.sleep(1); shot("07-keep")
signed = "5039379be5058a5ed1c1299b79ecf2304efda0e1fe75e8e62d91d656f5a11364" in subprocess.run("$(ls -d $ANDROID_HOME/build-tools/*/ | sort -V | tail -1)apksigner verify --print-certs " + apk, shell=True, capture_output=True, text=True).stdout
if signed:
    press("Connect"); find("Let Gemini read"); shot("08-connected"); press("Talk")
    ask("add milk to my tasks", "TurboKeep"); print("ok  TurboKeep was asked")
else: print("--  not signed with the suite's key: the other apps rightly refuse it")
press("Settings"); find("Listening"); shot("09-settings"); press("Look"); time.sleep(1); shot("10-look")
for style in ("Expressive", "Groove", "Jam", "Play", "Wired"):
    press(style); time.sleep(1.5); shot("look-" + style.lower())
press("Talk"); time.sleep(1); shot("11-talk-wired")
sh("input keyevent HOME"); time.sleep(2); crash("the end"); print("all of it worked")
