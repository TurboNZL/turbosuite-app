#!/bin/sh
# The Linux package, from a built program: scripts/package-desktop.sh VERSION OUTDIR
set -eu
cd "$(dirname "$0")/.."
version=$1 out=$2
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
chmod 755 "$root"
# Vosk comes as a library; what is downloaded must be the file that was looked at
curl -fsSL --retry 6 --retry-all-errors https://github.com/alphacep/vosk-api/releases/download/v0.3.45/vosk-linux-x86_64-0.3.45.zip -o "$root/vosk.zip"
echo "bbdc8ed85c43979f6443142889770ea95cbfbc56cffb5c5dcd73afa875c5fbb2  $root/vosk.zip" | sha256sum -c -
install -d "$root/pkg/DEBIAN" "$root/pkg/usr/lib/turbosuite" "$root/pkg/usr/bin" "$root/pkg/usr/share/doc/turbosuite"
unzip -oqj "$root/vosk.zip" '*/libvosk.so' -d "$root/pkg/usr/lib/turbosuite"
chmod 644 "$root/pkg/usr/lib/turbosuite/libvosk.so"
install -m755 native/desktop/target/release/turbosuite "$root/pkg/usr/lib/turbosuite/turbosuite"
ln -s ../lib/turbosuite/turbosuite "$root/pkg/usr/bin/turbosuite"
install -Dm644 native/desktop/turbosuite.desktop "$root/pkg/usr/share/applications/turbosuite.desktop"
install -Dm644 native/desktop/turbosuite.svg "$root/pkg/usr/share/icons/hicolor/scalable/apps/turbosuite.svg"
install -m644 LICENSE "$root/pkg/usr/share/doc/turbosuite/copyright"
cat > "$root/pkg/DEBIAN/control" <<CONTROL
Package: turbosuite
Version: $version
Architecture: amd64
Maintainer: TurboSuite <noreply@github.com>
Section: utils
Priority: optional
Depends: libc6 (>= 2.35), libstdc++6, libx11-6, libx11-xcb1, libxcursor1, libxi6, libxrandr2, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libvulkan1, libgl1, libegl1, pulseaudio-utils, speech-dispatcher, xdg-utils, libglib2.0-bin
Recommends: mesa-vulkan-drivers
Description: Talk to your computer, on your computer
 Say "Hey Turbo" or type: timers, the time, opening apps, directions, and Gemini if you give it a key.
 Speech is recognised on the computer itself.
CONTROL
mkdir -p "$out"
dpkg-deb --root-owner-group --build "$root/pkg" "$out/turbosuite-desktop-$version-linux.deb"
