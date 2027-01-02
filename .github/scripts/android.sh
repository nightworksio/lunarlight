#!/usr/bin/env bash
# Answers the shared vectors on Android: `jvm.sh android` runs it.
#
#   android.sh <directory of jars>
#
# The jars are those an application takes and the runner of the vectors. d8
# compiles them for the oldest Android the packages are for, as an
# application's own build does, and the runner runs on an emulator of each
# level below with `app_process`, on the system's own runtime and class library
# with nothing beside them. So what it proves is those Androids and not a
# Java's likeness of them. Each is an x86_64 one: a phone's arm64 is not
# proven here. On the newest the runner answers once more as an application's
# release build has it, shrunk by R8.
#
# It needs Linux on x86_64 with /dev/kvm, and the Android SDK that
# ANDROID_HOME names, for d8, adb and a platform to compile against, all of
# which GitHub's runners have. The emulator and the systems it runs are
# downloaded, each held to its SHA-256, into a directory that is removed.
set -euo pipefail

cd "$(dirname "$0")/../.."

google=https://dl.google.com/android/repository
emulator="emulator-linux_x64-16970787.zip"
emulator_sha256=a4405349d8a9c52136ab7861e5331dc40e85574bd91cb8889a298a2ff4c52e26
# The oldest is Android 10. The JIT of Android 9 compiles a function of the
# engine wrong once it has run for a while: `cassette`'s vectors are answered
# right with it off, and wrong with it on. Then one in the middle, and the
# newest.
levels=(29 33 35)
declare -A systems=(
  [29]="x86_64-29_r13.zip eaf28fa8c267b97a874ffbb8156a1038cc66c1a95167f9b6954a62da2c3091ee"
  [33]="x86_64-33_r17.zip 0455f853dcaf23e89b44f810e4b6391e8ef356326ec0e6c25b7f3f9de9ff5659"
  [35]="x86_64-35_r09.zip c67b9ba0ff5bc0eb6d046871bfa228af14d4d47b02f0cdae94f048e511b7566e"
)
# The components whose vectors the packages answer, as the runner reads them.
components=(cassette cloudevents doctor egress hls http locale messageformat openid problem redact schedule secret statement trace webhook)
# A runtime compiles what has run for a while, and one that compiles it wrong
# answers the first round right, so there are many.
rounds=8
serial="emulator-5554"
device=/data/local/tmp/lunarlight

jars="${1:?usage: android.sh <directory of jars>}"
sdk="${ANDROID_HOME:?the Android SDK is what ANDROID_HOME names}"
if [[ ! -w /dev/kvm ]]; then
  echo "android: /dev/kvm cannot be written, and an emulator without it boots for longer than a job runs" >&2
  exit 1
fi

work="$(mktemp -d)"
booted=""
stopped() {
  if [[ -n "$booted" ]]; then
    kill "$booted" 2>/dev/null || true
    wait "$booted" 2>/dev/null || true
    booted=""
  fi
}
ended() {
  stopped
  rm -rf "$work"
}
trap ended EXIT

# <url> <SHA-256> <directory it is unpacked into>
fetched() {
  local url="$1" hash="$2" unpacked="$3" archive="${work}/archive.zip"
  curl --fail --silent --show-error --location --proto '=https' --tlsv1.2 --retry 3 --retry-delay 2 \
    --retry-all-errors --output "$archive" "$url"
  echo "$hash  $archive" | sha256sum --check --quiet
  mkdir -p "$unpacked"
  unzip -q "$archive" -d "$unpacked"
  rm "$archive"
}

newest() {
  local directory="$1" pattern="$2"
  find "$directory" -mindepth 1 -maxdepth 1 -name "$pattern" | sort -V | tail -n 1
}

oldest="${levels[0]}"
echo "android: compiling for API ${oldest}"
tools="$(newest "${sdk}/build-tools" '[0-9]*.0.0')"
platform="$(newest "${sdk}/platforms" 'android-[0-9][0-9]')"
"${tools}/d8" --release --min-api "$oldest" --lib "${platform}/android.jar" --output "${work}/lunarlight.jar" "$jars"/*.jar
# R8 in full mode, as an application's release build runs it, with no rule but
# the application's own, for what is started. So a package that needs a class,
# a name or a file of its own kept fails here. d8's jar holds R8 too.
cat > "${work}/started.pro" <<PRO
-keep class io.nightworks.lunarlight.vectors.Device {
  public static void main(java.lang.String[]);
}
PRO
echo "android: shrinking with R8"
"${JAVA_HOME:+${JAVA_HOME}/bin/}java" -cp "${tools}/lib/d8.jar" com.android.tools.r8.R8 --release --min-api "$oldest" \
  --lib "${platform}/android.jar" --pg-conf "${work}/started.pro" --output "${work}/shrunk.jar" "$jars"/*.jar
# d8 writes code alone. What is left of the engine's module is a resource.
mkdir "${work}/resources"
for engine in "$jars"/lunarlight-engine-phone-*.jar "$jars"/lunarlight-engine-full-*.jar; do
  [[ -f "$engine" ]] || continue
  unzip -q -o "$engine" '*.meta' -d "${work}/resources"
done
(cd "${work}/resources" && zip -q -r ../lunarlight.jar .)
wc -c "${work}/lunarlight.jar" "${work}/shrunk.jar"

echo "android: fetching the emulator"
root="${work}/sdk"
fetched "${google}/${emulator}" "$emulator_sha256" "$root"
# The emulator takes a directory for an SDK by these two.
mkdir -p "${root}/platforms"
ln -s "${sdk}/platform-tools" "${root}/platform-tools"
export ANDROID_AVD_HOME="${work}/avd"
adb=("${sdk}/platform-tools/adb" -s "$serial")

# <level>: starts an emulator of it, and waits until it is up.
started() {
  local api="$1" system sum up="" second
  local images="${root}/system-images/android-${api}/google_apis"
  read -r system sum <<<"${systems[$api]}"
  echo "android: fetching Android API ${api}"
  fetched "${google}/sys-img/google_apis/${system}" "$sum" "$images"
  mkdir -p "${ANDROID_AVD_HOME}/api-${api}.avd"
  cat > "${ANDROID_AVD_HOME}/api-${api}.ini" <<INI
avd.ini.encoding=UTF-8
path=${ANDROID_AVD_HOME}/api-${api}.avd
target=android-${api}
INI
  cat > "${ANDROID_AVD_HOME}/api-${api}.avd/config.ini" <<INI
abi.type=x86_64
avd.ini.encoding=UTF-8
disk.dataPartition.size=6G
hw.cpu.arch=x86_64
hw.cpu.ncore=2
hw.lcd.density=160
hw.lcd.height=640
hw.lcd.width=320
hw.ramSize=2048
image.sysdir.1=system-images/android-${api}/google_apis/x86_64/
tag.id=google_apis
INI
  ANDROID_HOME="$root" ANDROID_SDK_ROOT="$root" "${root}/emulator/emulator" -avd "api-${api}" -port "${serial#emulator-}" \
    -no-window -no-audio -no-boot-anim -no-snapshot -no-metrics -gpu swiftshader_indirect -accel on \
    > "${work}/emulator.log" 2>&1 &
  booted=$!
  for ((second = 0; second < 300; second += 2)); do
    up="$("${adb[@]}" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r' || true)"
    if [[ "$up" == 1 ]] || ! kill -0 "$booted" 2>/dev/null; then
      break
    fi
    sleep 2
  done
  if [[ "$up" != 1 ]]; then
    echo "android: the emulator did not start; it said:" >&2
    cat "${work}/emulator.log" >&2
    exit 1
  fi
  echo "android: API ${api} is up after ${second} seconds"
}

# Makes the shell root. A device that has just come up may close the connection
# it is asked over, so it is asked a few times.
rooted() {
  local tried
  for ((tried = 0; tried < 5; tried += 1)); do
    if "${adb[@]}" root > /dev/null; then
      "${adb[@]}" wait-for-device
      return
    fi
    sleep 2
  done
  echo "android: the shell on API ${level} did not become root" >&2
  exit 1
}

wrong=""
jar=lunarlight.jar
# <last words> <class> <argument>...: runs a class of the runner, from `jar`,
# on the level that is up, which passes where its last words are these: what an uncaught
# error exits with is the runtime's own affair.
passed() {
  local words="$1" said
  shift
  said="$("${adb[@]}" shell "CLASSPATH=${device}/${jar} app_process ${device} io.nightworks.lunarlight.vectors.$* 2>&1" || true)"
  echo "$said"
  if ! tail -n 1 <<<"$said" | grep -q "^${words}"; then
    echo "android: $1 did not pass on API ${level}, and the device's log says:" >&2
    "${adb[@]}" logcat -d -s 'AndroidRuntime:*' >&2 || true
    wrong+=" ${level}"
  fi
}

for level in "${levels[@]}"; do
  started "$level"
  "${adb[@]}" shell mkdir -p "${device}/vectors"
  "${adb[@]}" push "${work}/lunarlight.jar" "${device}/" > /dev/null
  for component in "${components[@]}"; do
    "${adb[@]}" push "vectors/${component}" "${device}/vectors/" > /dev/null
  done
  # The heap an application has unless it asks for more.
  rooted
  "${adb[@]}" shell setprop dalvik.vm.heapgrowthlimit 192m
  passed 'answered [0-9]* vectors' Device "${device}/vectors" "$rounds"
  passed 'every call was in its budget' Pace
  if [[ "$level" == "${levels[-1]}" ]]; then
    "${adb[@]}" push "${work}/shrunk.jar" "${device}/" > /dev/null
    jar=shrunk.jar passed 'answered [0-9]* vectors' Device "${device}/vectors" 1
  fi
  # A million values are held twice by the runner, beside the engine, which
  # is more. They have the heap of `android:largeHeap`, on the newest level
  # alone, as they take minutes.
  if [[ "$level" == "${levels[-1]}" ]]; then
    "${adb[@]}" shell setprop dalvik.vm.heapgrowthlimit 512m
    passed 'answered [0-9]* vectors' Device "${device}/vectors" 1 large-heap
  fi
  stopped
  rm -rf "${ANDROID_AVD_HOME:?}" "${root}/system-images"
done
if [[ -n "$wrong" ]]; then
  echo "android: not all passed on API${wrong}" >&2
  exit 1
fi
