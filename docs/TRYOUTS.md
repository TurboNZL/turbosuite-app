# Try-outs in TurboSuite

TurboSuite lists test builds, marked as try-outs, with whether each installs over what is on the phone.

## To appear there
1. Publish the try-out as a release on **TurboNZL/turboui** (never on an app's own repository: its updater would take it).
2. Attach the Android APK and a file named exactly **`tryout.json`**, written by `scripts/tryout-json.sh` of this repository:

```sh
curl -fsSLO https://raw.githubusercontent.com/TurboNZL/turbosuite-app/main/scripts/tryout-json.sh
bash tryout-json.sh my-tryout.apk turbopantry TurboPantry "try-out 7" "The list is at the bottom now." > tryout.json
gh release upload <tag> tryout.json -R TurboNZL/turboui
```

A release without `tryout.json` is not listed. Of releases for the same app id, only the newest is. To withdraw one, delete its `tryout.json`.

## What the phone says
It compares the app id, signing certificate and version code with what is installed: installs as a new app, installs over the one you have,
is the one you have, or cannot be installed over it (another key, or older). After downloading it checks the file itself the same way.
Keep one signing key for all try-outs of an app, and count the version code up, or people have to remove the app and lose its data.
