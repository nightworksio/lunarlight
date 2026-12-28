#!/usr/bin/env bash
# The gates of the JVM packages, packages/jvm (SPEC 2.3): each component's
# over one of two engines, the C ABI built as a module for
# wasm32-unknown-unknown that imports nothing, which the build compiles to JVM
# bytecode.
#
# usage: jvm.sh [<step>...]
#   wasm      builds the two engines and writes each where the build reads it.
#   check     compiles every package for Java 11 and answers the vectors on
#             Java 11 and on Java 25.
#   package   writes each package as Maven Central would hold it, with its
#             sources and its documentation, into packages/jvm/build/repository,
#             and says how large what an application takes is.
#   notices   writes the notices of the crates in each engine beside it, which
#             `package` puts into its jars. A release's, with cargo-about.
#   android   answers the vectors on the oldest Android the packages are for,
#             and on later ones, each an emulator of this run (android.sh).
#   verification   writes the hash of every file the build takes again, after
#             a version of gradle/libs.versions.toml changed.
#   With none named, wasm check package.
#
# It needs a Java from 17 on to run Gradle, which JAVA_HOME names, and a Java
# 11 and a Java 25 for the tests, which Gradle finds and never downloads.
# `android` needs what android.sh does.
set -euo pipefail

cd "$(dirname "$0")/../.."

packages=packages/jvm
# The components each engine carries. An application that takes one carries its
# engine whole, so what a phone is handed has one of its own. The zones are
# left out, as every Java and every Android has zones of its own.
phone=hls,http,schedule,secret
full=cassette,cloudevents,doctor,egress,locale
full+=,messageformat,messageformat-dates,messageformat-lists,messageformat-numbers
full+=,problem,redact,secret,statement,trace
full+=,webhook,webhook-id-token,webhook-sign
# The bytes of a jar are nothing beside a log read three times faster.
full+=,fast-patterns
# The wrapper's own code, which Gradle publishes the SHA-256 of beside each
# release: it is what fetches Gradle, held to the hash in
# gradle-wrapper.properties, so it is held to its own before it runs.
wrapper=621008afc4f5d59357fcf06ffa644dd5aade5e091bdc363742710445f73cdaf8

gradle() {
  local jar="${packages}/gradle/wrapper/gradle-wrapper.jar" found
  found="$(python3 -c 'import hashlib, sys; print(hashlib.sha256(open(sys.argv[1], "rb").read()).hexdigest())' "$jar")"
  if [[ "$found" != "$wrapper" ]]; then
    echo "jvm: ${jar} is not the wrapper Gradle publishes: its SHA-256 is ${found}" >&2
    exit 1
  fi
  "${packages}/gradlew" --project-dir "$packages" --no-daemon --console plain "$@"
}

# <engine> <components>: builds one and writes it where its project reads it.
engine() {
  local written="${packages}/engine-$1/lunarlight.wasm"
  LUNARLIGHT_C_FEATURES="$2" .github/scripts/c.sh wasm
  install -m 0644 target/wasm32-unknown-unknown/release/lunarlight_c.wasm "$written"
  echo "jvm: the module of the $1 engine is $(wc -c <"$written") bytes"
}

# <engine> <components>: the notices of the crates in it.
noticed() {
  local engine="$1" components="$2"
  .github/scripts/third_party.py bindings/c/Cargo.toml wasm32-unknown-unknown "$components" \
    > "${packages}/engine-${engine}/NOTICE-THIRD-PARTY.txt"
}

# The engines the packages carry, which no step but wasm writes.
built() {
  local each
  for each in phone full; do
    if [[ ! -f "${packages}/engine-${each}/lunarlight.wasm" ]]; then
      echo "jvm: the ${each} engine is not built; jvm.sh wasm builds it" >&2
      exit 1
    fi
  done
}

step() {
  local name="$1"
  echo "jvm: ${name}"
  case "$name" in
    wasm)
      engine phone "$phone"
      engine full "$full"
      ;;
    notices)
      noticed phone "$phone"
      noticed full "$full"
      ;;
    check)
      built
      gradle check
      ;;
    package)
      built
      # What an older build wrote is no part of this one.
      rm -rf "${packages}/build/repository"
      gradle publishAllPublicationsToLocalRepository :vectors:device
      echo "jvm: the bytes of each jar an application takes, the runner of the vectors beside them"
      wc -c "${packages}"/vectors/build/device/*.jar
      ;;
    android)
      built
      gradle :vectors:device
      .github/scripts/android.sh "${packages}/vectors/build/device"
      ;;
    verification)
      built
      gradle --write-verification-metadata sha256 check javadoc
      ;;
    *)
      echo "jvm: ${name} is no step; name wasm, check, package, notices, android or verification" >&2
      exit 2
      ;;
  esac
}

steps=("$@")
[[ "$#" -gt 0 ]] || steps=(wasm check package)
for name in "${steps[@]}"; do
  step "$name"
done
