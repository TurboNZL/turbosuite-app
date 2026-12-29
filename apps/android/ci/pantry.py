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
press("Connect", exact=True); time.sleep(6); shot("p1-paired")
sh(f"am start -W -n {APP}/turbonzl.suite.ui.MainActivity"); find("Welcome to TurboSuite", tries=30)
press("Start", scroll=True); press("Apps"); press("TurboPantry"); find("You can say"); shot("p2-page"); print("ok  TurboSuite accepts its commands")
press("Connect", exact=True); time.sleep(1); press("Talk", exact=True)

def said(text, cold=False):
    """types it, and gives back what TurboPantry answered and how long that took"""
    press("Ask or tell it something"); write(text); adb("logcat", "-c")
    if cold:
        # TurboSuite wakes the app when it opens, so it is ended only now, right before the command
        send = find("Send"); sh(f"am kill {PANTRY}"); time.sleep(0.7); print("   ", "still running" if sh(f"pidof {PANTRY}", check=False).strip() else "not running"); tap(send)
    else: press("Send")
    m = sees(PANTRY.replace(".", r"\.") + r" (\S+) ok=(\S+) (\d+) ms: (.*)")
    print(f"    {text!r} -> {m[1]} ok={m[2]} {m[3]} ms: {m[4]}"); said.command = m[1]
    return m[2] == "true", int(m[3]), m[4]
for text, ok in (("add two litres of milk to the shopping list", True), ("put flour and eggs on the groceries", True), ("whats on the shopping list", True), ("take milk off the shopping list", True), ("take marmalade off the shopping list", False),
                 ("do we have any flour", None), ("what are we running low on", None), ("find a recipe for lasagne", None)):
    good, ms, words = said(text)
    assert words.strip(), text
    if ok is not None: assert good == ok, f"{text}: {words}"
    assert ms < 6000, f"{text}: too slow"
shot("p3-answers")
left = items().lower(); assert "flour" in left and "eggs" in left, left[:400]; print("ok  the server has what was asked for")
# said of things TurboPantry knows by now (it only notes what it knows): on the list, and marked in the kitchen
for text, command, words_have in (("were out of milk", "out_item", "out of Milk"), ("were nearly out of eggs", "low_item", "running low on Eggs")):
    good, ms, words = said(text); assert good and said.command == command and words_have in words and ms < 6000, f"{text}: {said.command} {words}"
print("ok  out and running low are told apart")
for i in range(4):
    good, ms, words = said("whats on the shopping list", cold=True); print(f"ok  from cold: {ms} ms"); assert good, words
shot("p4-cold"); print("all of it worked")
