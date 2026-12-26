#!/bin/sh
# Fetches sherpa-onnx for Android (Apache 2.0) into the app. It is not on Maven Central, and too large for this repository.
set -e
to="$(dirname "$0")/../apps/android/app/libs/sherpa-onnx.aar"; sum=0a8a733aeec4da28f0a22375606ee1c7d8b9c7125babd707a9a0d4e3a3975087
mkdir -p "$(dirname "$to")"
echo "$sum  $to" | sha256sum -c --quiet 2>/dev/null && exit 0
curl -fsSL --retry 5 -o "$to" https://github.com/k2-fsa/sherpa-onnx/releases/download/v2.0.4/sherpa-onnx-static-link-onnxruntime-2.0.4.aar
echo "$sum  $to" | sha256sum -c --quiet
