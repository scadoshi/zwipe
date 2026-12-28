#!/usr/bin/env bash
# Patch the dx-generated AndroidManifest.xml for two crash/UX bugs that the
# default manifest causes.
#
# 1. launchMode="singleTask" — without it MainActivity defaults to `standard`,
#    so any EXPLICIT start of the component while an instance already exists
#    (notification tap, another app, an app shortcut, the Play Store's "Open"
#    button after an update) creates a SECOND Activity in the live process.
#    The app is a NativeActivity, so that second creation re-runs wry/tao's
#    native init, and ndk_context::initialize_android_context panics on
#    `assert!(previous.is_none())`. singleTask reuses the existing instance via
#    onNewIntent instead. Reproduced and verified on device 2026-08-17: the
#    same `am start` panics without it and is clean with the instance reused.
#
# 2. A fuller configChanges — dx generates only
#    orientation|screenLayout|screenSize|keyboardHidden, so any other change
#    of the system's RECREATES the Activity. That path does reach onDestroy,
#    where back_handler.sh's process kill fires, so the app silently vanishes
#    mid-session. Each added name is one a person can set off:
#      uiMode              dark or light, which auto dark mode switches at sunset
#      locale              the phone's language, or the app's own
#      layoutDirection     sent with every locale change, so locale needs it
#      density, fontScale  display size and font size
#      fontWeightAdjustment  bold text
#      keyboard, navigation  a keyboard plugged in or out
#      smallestScreenSize  a window that changes size, as in split screen
#      assetsPaths         the phone's colors: Android swaps its theme overlay
#                          when a new color or wallpaper is picked, and at
#                          first boot
#    assetsPaths is new in API 36, so the Gradle project has to compile against
#    36 (debug_apk.sh and the release steps both raise it); older phones honor
#    the flag all the same.
#
# 3. allowBackup="false" on <application> — dx emits no backup attributes, so
#    Android's default (true) puts the app's files/ dir, and with it
#    session.json holding the refresh token, into Auto Backup (Google Drive)
#    and `adb backup` archives. Nothing in the app is worth backing up; the
#    session is re-created by logging in.
#
# 4. screenOrientation="portrait" on MainActivity — dx emits none, so the app
#    rotates to landscape with the phone. The layout is built for portrait
#    only, as iOS's UISupportedInterfaceOrientations in Dioxus.toml says.
#
# 5. <uses-feature android.hardware.screen.portrait required="false"> — a
#    portrait lock makes Android infer that feature as required, and Play
#    then blocks review (1.26.0 vc80) because it hides the app from devices
#    that only report landscape. Marked optional, the lock still holds.
#
# dx REGENERATES AndroidManifest.xml on every `dx bundle`, so run this AFTER
# `dx bundle` and BEFORE the Gradle repackage — the same window as
# launcher_icons.sh and back_handler.sh. `patch_bundle.sh` runs all three.
#
# Usage: zcripts/android/manifest.sh [ANDROID_MANIFEST_XML]
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
MANIFEST="${1:-$REPO_ROOT/target/dx/zwiper/release/android/app/app/src/main/AndroidManifest.xml}"

[ -f "$MANIFEST" ] || { echo "AndroidManifest.xml not found: $MANIFEST" >&2; exit 1; }

CONFIG_CHANGES="orientation|screenLayout|screenSize|smallestScreenSize|keyboard|keyboardHidden|navigation|uiMode|locale|layoutDirection|density|fontScale|fontWeightAdjustment|assetsPaths"

python3 - "$MANIFEST" "$CONFIG_CHANGES" <<'PY'
import re, sys

path, config_changes = sys.argv[1], sys.argv[2]
src = open(path).read()

# The MainActivity open tag, however dx has wrapped its attributes.
m = re.search(r'<activity\b[^>]*android:name="dev\.dioxus\.main\.MainActivity"[^>]*>', src)
if not m:
    sys.exit("MainActivity <activity> tag not found — did dx change its manifest template?")
tag = m.group(0)
patched = tag

# 1. configChanges: replace whatever dx emitted with our fuller set.
if 'android:configChanges="' in patched:
    patched = re.sub(r'android:configChanges="[^"]*"',
                     f'android:configChanges="{config_changes}"', patched)
else:
    patched = patched.replace("<activity", f'<activity android:configChanges="{config_changes}"', 1)

# 2. launchMode: add it if absent, correct it if dx ever starts emitting one.
if 'android:launchMode="' in patched:
    patched = re.sub(r'android:launchMode="[^"]*"', 'android:launchMode="singleTask"', patched)
else:
    patched = patched.replace("<activity", '<activity android:launchMode="singleTask"', 1)

# 4. screenOrientation: portrait only, the same rule.
if 'android:screenOrientation="' in patched:
    patched = re.sub(r'android:screenOrientation="[^"]*"', 'android:screenOrientation="portrait"', patched)
else:
    patched = patched.replace("<activity", '<activity android:screenOrientation="portrait"', 1)

if patched != tag:
    src = src.replace(tag, patched, 1)

# 3. allowBackup on the <application> tag: add it if absent, force it if dx
#    ever starts emitting one.
m = re.search(r'<application\b[^>]*>', src)
if not m:
    sys.exit("<application> tag not found — did dx change its manifest template?")
app_tag = m.group(0)
if 'android:allowBackup="' in app_tag:
    app_patched = re.sub(r'android:allowBackup="[^"]*"', 'android:allowBackup="false"', app_tag)
else:
    app_patched = app_tag.replace("<application", '<application android:allowBackup="false"', 1)
if app_patched != app_tag:
    src = src.replace(app_tag, app_patched, 1)

# 5. The portrait screen as an optional feature, so the lock above doesn't
#    filter the app off landscape-only devices on Play.
feature = '<uses-feature android:name="android.hardware.screen.portrait" android:required="false" />'
if 'android.hardware.screen.portrait' not in src:
    src = src.replace(app_patched, feature + "\n    " + app_patched, 1)

open(path, "w").write(src)

print("launchMode=singleTask, screenOrientation=portrait (optional feature), allowBackup=false, configChanges=" + config_changes)
PY

echo "Patched MainActivity attributes into $MANIFEST"
