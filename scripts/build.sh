#!/usr/bin/env bash
# Builds a real APK; AXP_ACTION=smoke also installs it on the connected emulator
# or device and drives the real widgets. Needs ANDROID_HOME, an NDK and JDK 17.
# `axp` sets these; the defaults build a vendored example.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd -P)"
app="${AXP_APP_NAME:-counter}"
action="${AXP_ACTION:-build}"
# Strict consumer mode refuses implicit vendored IR and verifies exact bytes.
bash "$root/scripts/verify-pinned-guest.sh"
gradle_version=8.10.2
gradle_home="$root/.build/gradle-$gradle_version"

if [ ! -x "$gradle_home/bin/gradle" ]; then
  mkdir -p "$root/.build"
  zip="$root/.build/gradle-$gradle_version.zip"
  base="https://services.gradle.org/distributions/gradle-$gradle_version-bin.zip"
  curl -fsSL "$base" -o "$zip"
  want="$(curl -fsSL "$base.sha256")"
  got="$( (sha256sum "$zip" 2>/dev/null || shasum -a 256 "$zip") | cut -d' ' -f1)"
  [ "$want" = "$got" ] || { echo "gradle checksum mismatch" >&2; exit 1; }
  (cd "$root/.build" && unzip -q "$zip")
fi

args=(-p "$root" --no-daemon --console=plain ":app:assembleDebug" "-PaxpApp=$app")
[ -n "${AXP_GUEST_LL:-}" ] && args+=("-PaxpGuestLl=$AXP_GUEST_LL")
[ -n "${AXP_SMOKE_C:-}" ] && args+=("-PaxpSmokeC=$AXP_SMOKE_C")
"$gradle_home/bin/gradle" "${args[@]}"
# Recheck the exact compiler guest bytes after the platform build.
bash "$root/scripts/verify-pinned-guest.sh"
apk="$root/app/build/outputs/apk/debug/app-debug.apk"
out="${AXP_OUT:-$root/.build/android/$app}"
mkdir -p "$out"
cp "$apk" "$out/$app.apk"
echo "built $out/$app.apk"

[ "$action" = build ] && exit 0
adb="$ANDROID_HOME/platform-tools/adb"
pkg=org.attoxp.android.app
"$adb" install -r "$apk" >/dev/null
"$adb" logcat -c
case "$action" in
  run) "$adb" shell am start -n "$pkg/org.attoxp.android.MainActivity" ;;
  smoke)
    "$adb" shell am force-stop "$pkg"
    "$adb" shell am start -n "$pkg/org.attoxp.android.MainActivity" --ez axp_smoke true >/dev/null
    line=""
    for _ in $(seq 1 300); do
      line="$("$adb" logcat -d -s AttoXP:* | grep -m1 'AXP_SMOKE' || true)"
      [ -n "$line" ] && break
      sleep 0.2
    done
    sleep 3 # the app holds its final screen for this capture
    "$adb" exec-out screencap -p > "$out/smoke.png" || true
    if [ -z "$line" ]; then
      echo "no smoke result; logcat tail:" >&2
      "$adb" logcat -d | tail -60 >&2
      exit 1
    fi
    echo "$line"
    case "$line" in *"AXP_SMOKE PASS"*) ;; *) exit 1 ;; esac
    ;;
  *) echo "unknown AXP_ACTION: $action" >&2; exit 64 ;;
esac
