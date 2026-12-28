#!/usr/bin/env python3
"""TurboPantry's own build beside a real TurboSuite: is it accepted, does every command arrive, and how long does it take when the app is not running?
Needs out/emulator.apk (TurboSuite), out/other/app.apk (TurboPantry) and pantry.json with the throwaway server's address and token."""
import base64, json, re, time, urllib.request
from phone import *
PANTRY = "turbonzl.turbopantry.android"
server = json.load(open("pantry.json"))
def items():
    r = urllib.request.Request(server["url"] + server["probe"], headers={"Authorization": "Bearer " + server["token"]}); return urllib.request.urlopen(r).read().decode()

adb("install", "-r", "out/other/app.apk"); adb("install", "-r", "out/emulator.apk")
code = "TP1-" + base64.urlsafe_b64encode(json.dumps({"u": server["url"].replace("127.0.0.1", "10.0.2.2"), "t": server["token"]}).encode()).decode().rstrip("=")
sh(f"am start -a android.intent.action.SEND -t text/plain --es android.intent.extra.TEXT {code} -n {PANTRY}/app.turbopantry.MainActivity"); time.sleep(4)
press("Connect"); time.sleep(6); shot("p1-paired")
sh(f"am start -W -n {APP}/turbonzl.suite.ui.MainActivity"); find("Welcome to TurboSuite", tries=30)
press("Start", scroll=True); press("Apps"); press("TurboPantry"); find("You can say"); shot("p2-page"); print("ok  TurboSuite accepts its commands")
press("Connect"); time.sleep(1); press("Talk")

def said(text):
    """types it, and gives back what TurboPantry answered and how long that took"""
    press("Ask or tell it something"); sh("input text '" + text.replace(" ", "%s").replace("'", "") + "'"); adb("logcat", "-c"); press("Send")
    m = sees(PANTRY.replace(".", r"\.") + r" (\S+) ok=(\S+) (\d+) ms: (.*)")
    print(f"    {text!r} -> {m[1]} ok={m[2]} {m[3]} ms: {m[4]}"); return m[2] == "true", int(m[3]), m[4]
for text, ok in (("add two litres of milk to the shopping list", True), ("put flour and eggs on the groceries", True), ("whats on the shopping list", True), ("take milk off the shopping list", True), ("take marmalade off the shopping list", False),
                 ("do we have any flour", None), ("what are we running low on", None), ("find a recipe for lasagne", None)):
    good, ms, words = said(text)
    assert words.strip(), text
    if ok is not None: assert good == ok, f"{text}: {words}"
    assert ms < 6000, f"{text}: too slow"
shot("p3-answers")
left = items().lower(); assert "flour" in left and "eggs" in left, left[:400]; print("ok  the server has what was asked for")
for i in range(3):
    sh("input keyevent HOME"); time.sleep(1); sh(f"am kill {PANTRY}"); time.sleep(1)
    running = sh(f"pidof {PANTRY}", check=False).strip(); sh(f"am start -W -n {APP}/turbonzl.suite.ui.MainActivity"); time.sleep(1)
    good, ms, words = said("whats on the shopping list"); print(f"{'--  it was still running' if running else 'ok  cold start'}: {ms} ms"); assert good, words
shot("p4-cold"); print("all of it worked")
