#!/usr/bin/env bash
# The gates of the JVM packages, packages/jvm (SPEC 2.3): each component's
# over one of two engines, the C ABI built as a module for
# wasm32-unknown-unknown that imports nothing, which the build compiles to JVM
# bytecode.
#
# usage: jvm.sh [<step>...]
#   wasm      builds the two engines and writes each where the build reads it.
#   check     compiles every package for Java 11 and answers the vectors on
#             Java 11 and on Java 25, and holds every line of the packages'
#             own code to a test that runs it (the build's `coverage`,
#             JaCoCo), an engine's module aside, which is the Rust
#             workspace's code compiled to bytecode.
#   mutants   every mutant of the classes of SHARD of SHARDS (0 of 1 where
#             they are unset), by PIT (the build's `mutants`): each file of a
#             package's own code whose place in the sorted list is SHARD
#             modulo SHARDS, and where BASE names a commit, only those
#             changed since it. A mutant no test notices fails, as one no
#             test reaches does. A shard with no file says so and passes.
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
# A step that needs no other runs whatever another said, and the run ends red
# with a list of those that failed (steps.sh). Without an
# engine, where wasm failed, the steps that need it are left out.
#
# It needs a Java from 17 on to run Gradle, which JAVA_HOME names, and a Java
# 11 and a Java 25 for the tests, which Gradle finds and never downloads.
# `android` needs what android.sh does.
set -euo pipefail

cd "$(dirname "$0")/../.."
# shellcheck source=steps.sh
. .github/scripts/steps.sh

packages=packages/jvm
# The components each engine carries. An application that takes one carries its
# engine whole, so what a phone is handed has one of its own. The zones are
# left out, as every Java and every Android has zones of its own.
phone=hls,http,schedule,secret
full=cassette,cloudevents,doctor,egress,locale
full+=,messageformat,messageformat-dates,messageformat-lists,messageformat-numbers
full+=,openid,problem,redact,secret,statement,trace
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

# The classes of this shard's files, as PIT's globs, comma separated: each
# file of a package's own code, `generator` and `vectors` aside, every one or
# those BASE's change added or changed, and the class it is named for with
# the classes inside it.
mutable() {
  local shard="${SHARD:-0}" shards="${SHARDS:-1}" pattern='^[a-z-]+/src/main/java/.+[.]java$'
  if [[ -n "${BASE:-}" ]]; then
    git -C "$packages" diff --name-only --relative --diff-filter=d "$BASE" HEAD -- .
  else
    git -C "$packages" ls-files -- .
  fi | grep -E "$pattern" | grep -vE '^(generator|vectors)/' | LC_ALL=C sort \
    | awk -v shard="$shard" -v shards="$shards" '(NR - 1) % shards == shard' \
    | sed -E 's#^[a-z-]+/src/main/java/(.+)[.]java$#\1#; s#/#.#g; s#.*#&,&$*#' | paste -sd, -
}

# What a step that needs both engines does, which the first failure in it
# ends; in `check` Gradle goes on with every task that needs none that failed.
done_by() {
  local name="$1"
  case "$name" in
    check)
      built
      gradle --continue check coverage
      ;;
    mutants)
      built
      local classes
      classes="$(mutable)"
      if [[ -z "$classes" ]]; then
        echo "jvm: shard ${SHARD:-0} of ${SHARDS:-1} has no class to mutate${BASE:+ changed since ${BASE}}"
        return
      fi
      echo "jvm: shard ${SHARD:-0} of ${SHARDS:-1} mutates ${classes}"
      local report="${packages}/build/mutants/mutations.csv" code=0
      rm -f "$report"
      gradle mutants -Plunarlight.mutate="$classes" || code=$?
      # PIT names what was not noticed in its report alone. A mutant whose
      # tests ran out of time or of memory was noticed.
      if [[ "$code" -ne 0 && -f "$report" ]]; then
        echo "jvm: the mutants no test noticed:"
        awk -F, '$6 !~ /^(KILLED|TIMED_OUT|MEMORY_ERROR|NON_VIABLE)$/ {
          mutator = $3; sub(/.*[.]/, "", mutator)
          print "  " $2 ":" $5 " " $4 " " mutator ": " $6
        }' "$report"
      fi
      return "$code"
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
      # PIT on one class, so what `mutants` takes is resolved and written too.
      gradle --write-verification-metadata sha256 check coverage javadoc mutants \
        -Plunarlight.mutate=io.nightworks.lunarlight.secret.Secret
      ;;
    *) return 2 ;;
  esac
}

step() {
  local name="$1"
  echo "jvm: ${name}"
  case "$name" in
    wasm)
      try "wasm, the phone engine" engine phone "$phone"
      try "wasm, the full engine" engine full "$full"
      ;;
    notices)
      try "notices, the phone engine's" noticed phone "$phone"
      try "notices, the full engine's" noticed full "$full"
      ;;
    check | mutants | package | android | verification)
      if passed wasm; then
        try "$name" done_by "$name"
      else
        echo "jvm: ${name} is left out, as it needs both engines, which were not built"
      fi
      ;;
    *)
      echo "jvm: ${name} is no step; name wasm, check, mutants, package, notices, android or verification" >&2
      exit 2
      ;;
  esac
}

steps=("$@")
[[ "$#" -gt 0 ]] || steps=(wasm check package)
for name in "${steps[@]}"; do
  step "$name"
done
tried jvm
