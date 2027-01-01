#!/usr/bin/env python3
"""TurboDroid Auto in a real Android Auto: developer mode on the phone side, then Google's desktop head unit as the car."""
import glob, re, subprocess, time, zipfile
from phone import *

GEAR = "com.google.android.projection.gearhead"
def say(title, text): print(f"--- {title}\n{text}", flush=True)
def screen(name):
    shot(name); say(name, [n.get("text") or n.get("content-desc") for n in nodes() if n.get("text") or n.get("content-desc")])

say("built in", sh(f"pm list packages -f | grep -iE 'gearhead|maps|googlequicksearch'", check=False))
say("its version", sh(f"dumpsys package {GEAR} | grep -E 'versionName|flags=' | head", check=False))
files = glob.glob("aa/*"); say("fetched", files)
apks = [f for f in files if f.endswith(".apk")]
for f in files:
    if f.endswith((".xapk", ".apks", ".zip")):
        z = zipfile.ZipFile(f); z.extractall("aa/split"); say("inside", z.namelist()); apks = glob.glob("aa/split/*.apk")
def signer(apk): return subprocess.run(f"$(ls -d $ANDROID_HOME/build-tools/*/ | sort -V | tail -1)apksigner verify --print-certs '{apk}' | grep -iE 'DN:|SHA-256'", shell=True, capture_output=True, text=True).stdout
built = sh(f"pm path {GEAR}").split(":", 1)[1].split()[0]; adb("pull", built, "aa/built-in.bin")
say("built-in signer", signer("aa/built-in.bin"))
for a in apks: say("fetched signer " + a, signer(a))
r = subprocess.run(["adb", "install-multiple", "-r", "-i", "com.android.vending", *apks], capture_output=True, text=True); say("install", r.stdout + r.stderr)
say("now", sh(f"dumpsys package {GEAR} | grep -E 'versionName|flags=' | head", check=False))
adb("install", "-r", "out/emulator.apk")
# the car's own app, as it comes from TurboSuite
adb("install", "-r", "out/car.apk")
APPF = "turbonzl.suite.ui.MainActivity"
sh(f"am start -W -n {APP}/{APPF}"); time.sleep(5)
for p in ("RECORD_AUDIO", "POST_NOTIFICATIONS"): sh(f"pm grant {APP} android.permission.{p}")
# the song the car test shows, first with the buttons as they were
def song(how): subprocess.run(["adb", "shell", f"run-as {APP} sh -c 'mkdir -p files && cat > files/test.car'"], input=how.encode(), check=True)
song("raw")

def texts(): return [n.get("text") or n.get("content-desc") for n in nodes() if n.get("text") or n.get("content-desc")]
def button(*names):
    for n in nodes():
        if (n.get("text") or n.get("content-desc") or "").strip().lower() in names: tap(n); time.sleep(2); return True
    return False
# what Android Auto asks for before it shows anything in the car
for p in re.findall(r"(android\.permission\.[A-Z_]+|com\.google\.android\.gms\.permission\.[A-Z_]+): granted=false", sh(f"dumpsys package {GEAR}")): sh(f"pm grant {GEAR} {p}", check=False)
listeners = sorted(set(re.findall(GEAR + r"/[\w.$]+", sh("cmd package query-services --brief -a android.service.notification.NotificationListenerService"))))
say("listeners", listeners)
for l in listeners: sh(f"cmd notification allow_listener '{l}'", check=False)
say("allowed", sh("settings get secure enabled_notification_listeners"))
for p in ("ACCESS_FINE_LOCATION", "ACCESS_COARSE_LOCATION"): sh(f"pm grant com.google.android.apps.maps android.permission.{p}", check=False)
# developer mode: the version, ten times; then unknown sources (this app is not from Play) and the head unit server
sh(f"am start -n {GEAR}/.companion.settings.DefaultSettingsActivity"); time.sleep(6)
for _ in range(4): sh("input swipe 540 1900 540 300 200"); time.sleep(1)
v = find("Version", exact=True)
for _ in range(12): tap(v); time.sleep(0.4)
time.sleep(1); screen("dev-ask"); button("ok", "allow")
press("More options"); screen("menu"); press("Developer settings"); screen("developer")
for i in range(12):
    if any("Unknown sources" == t for t in texts()): press("Unknown sources"); break
    sh("input swipe 540 1800 540 900 300"); time.sleep(1)
screen("unknown-sources"); sh("input keyevent BACK"); time.sleep(2)
press("More options"); press("Start head unit server"); screen("server")

adb("forward", "tcp:5277", "tcp:5277")
open("dhu.ini", "w").write("[general]\nresolution = 1280x720\ndpi = 160\n")
home = os.environ["ANDROID_HOME"] + "/extras/google/auto"
def connect():
    global dhu
    dhu = subprocess.Popen(["xvfb-run", "-a", "-s", "-screen 0 1920x1080x24", f"{home}/desktop-head-unit", "-c", os.path.abspath("dhu.ini")], stdin=subprocess.PIPE, stdout=open("shots/dhu.log", "w"), stderr=subprocess.STDOUT, text=True)
    time.sleep(20)
def tell(c, wait=2):
    if dhu.poll() is None: dhu.stdin.write(c + "\n"); dhu.stdin.flush()
    time.sleep(wait)
def car(name): tell(f"screenshot {os.path.abspath('shots')}/car-{name}.png", 3)
connect()
# the first time, the phone asks a few things
for i in range(10):
    screen(f"phone-{i}")
    say("top", sh("dumpsys activity activities | grep -m3 -E 'topResumedActivity|mFocusedApp'", check=False)); time.sleep(5)
    if not button("continue", "agree", "i agree", "accept", "allow", "next", "ok", "while using the app", "got it", "done", "turn on", "not now", "skip", "start"): break
# the first connection may end itself once the setup is through
if dhu.poll() is not None: connect()
# the car: the grid at the bottom left, our app in it, then the same corner again for the map view and its media card
# wait for the map view to have settled, then: the grid, our app, and the same corner again for the map view and its media card
time.sleep(40); car("1-first")
def open_app(): tell("tap 40 676", 5); tell("tap 241 388", 10)
def map_view(): tell("tap 40 676", 8)
open_app(); car("2-app-before")
map_view(); car("3-map-before")
# the same with the change: Talk makes our service show the song afresh, nine seconds later
song("new"); open_app(); tell("tap 785 645", 16); car("4-app-after")
map_view(); car("5-map-after")
tell("tap 1095 662", 3); car("6-talk-pressed")
# the microphone, asked for by TurboSuite while only the car's app is on the car's screen
mic = sh("logcat -d -s TurboSuite | grep 'mic in the car'", check=False); say("mic", mic)
screen("phone-end"); say("dhu", open("shots/dhu.log").read()[-600:])
if "silenced=false" not in mic: raise SystemExit("the car does not get the microphone through to TurboSuite")
