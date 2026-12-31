"""Uses an app on a running emulator as a person would: find words on the screen, press them, look at the log."""
import os, re, subprocess, sys, time, xml.etree.ElementTree as ET
APP = "turbonzl.turbodroidauto.android"
os.makedirs("shots", exist_ok=True)

def adb(*a, check=True, **k): return subprocess.run(["adb", *a], check=check, capture_output=True, **k).stdout
def sh(c, check=True): return adb("shell", c, check=check).decode(errors="replace")
sh("cmd uimode night yes")  # dark, as it is used and shown on the website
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
def find(label, tries=12, scroll=False, exact=False):
    for i in range(tries):
        for n in nodes():
            if (label in (n.get("text"), n.get("content-desc"))) if exact else (label in (n.get("text") or "") or label in (n.get("content-desc") or "")):
                if box(n)[3] < 2330 or not scroll: return n
        crash(f"looking for {label}")
        if scroll: sh("input swipe 540 1500 540 900 300")
        time.sleep(1.5)
    shot("missing"); print("On the screen:", [n.get("text") or n.get("content-desc") for n in nodes() if n.get("text") or n.get("content-desc")])
    sys.exit(f"not there: {label}")
def press(label, **k): tap(find(label, **k)); time.sleep(1.5); crash(label)
def ask(text, answer):
    press("Ask or tell it something"); sh("input text '" + text.replace(" ", "%s") + "'"); press("Send"); find(answer, tries=20); print("ok ", text, "->", answer)
def sees(what, tries=30):
    for _ in range(tries):
        log = subprocess.run(["adb", "logcat", "-d", "-s", "TurboSuite"], capture_output=True, text=True).stdout
        m = re.search(what, log)
        if m: return m
        crash(what); time.sleep(1)
    shot("missing"); sys.exit(f"not in the log: {what}\n{log[-3000:]}")

def write(text):
    """in pieces, and only on when all of it is there: a slow emulator drops letters"""
    for i in range(0, len(text), 10): sh("input text '" + text[i:i + 10].replace(" ", "%s") + "'"); time.sleep(0.3)
    find(text, exact=True)
