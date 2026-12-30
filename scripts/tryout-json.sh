#!/usr/bin/env bash
# Describes a try-out APK so TurboSuite can list it and say, before anything is downloaded, whether it installs over what is on the phone.
# Attach the output, named tryout.json, to the same release on TurboNZL/turboui as the APK (docs/TRYOUTS.md).
#   tryout-json.sh <apk> <app> <Name> "<title>" "<one line about it>" > tryout.json
# Needs ANDROID_HOME with build-tools (GitHub's runners have it).
set -euo pipefail
[ $# -eq 5 ] || { sed -n '2,5p' "$0" >&2; exit 2; }
tools=$(ls -d "$ANDROID_HOME"/build-tools/*/ | sort -V | tail -1)
badge=$("${tools}aapt2" dump badging "$1")
cert=$("${tools}apksigner" verify --print-certs "$1" | grep -m1 -i 'certificate SHA-256' | awk '{print tolower($NF)}')
field() { printf '%s\n' "$badge" | sed -n "s/^package:.* $1='\([^']*\)'.*/\1/p"; }
APK=$(basename "$1") APP=$2 NAME=$3 TITLE=$4 NOTES=$5 PACKAGE=$(field name) CODE=$(field versionCode) VERSION=$(field versionName) CERT=$cert python3 -c '
import json, os
e = os.environ
print(json.dumps({"app": e["APP"], "name": e["NAME"], "title": e["TITLE"], "notes": e["NOTES"], "apk": e["APK"],
                  "package": e["PACKAGE"], "versionCode": int(e["CODE"]), "version": e["VERSION"], "cert": e["CERT"]}, indent=1))'
