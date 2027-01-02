#!/usr/bin/env bash
# The gates of the Swift package, packages/swift (SPEC 2.3): its modules
# over the C ABI, which they link. On Linux that is the shared library c.sh
# builds, and on a Mac an XCFramework of static libraries for iOS, its
# simulator and macOS, written here and never committed.
#
# usage: swift.sh [<step>...]
#   engine     builds the C ABI and puts it where Package.swift reads it.
#   fmt        fails where swift-format would write a file otherwise.
#   pointers   fails where a file but Lunarlight/Native.swift holds a raw
#              pointer.
#   vectors    the tests, which answer the vectors of every component and
#              show that nothing prints a secret; on a Mac under
#              AddressSanitizer, which finds what is freed twice or read
#              after it was freed on either side of the ABI.
#   threads    the tests that use one thing from many tasks at once, under
#              ThreadSanitizer, which finds what two threads touch with
#              nothing between them. Linux's.
#   uncovered  prints the lines of the package that `vectors` did not run.
#   ios        builds every module for iOS and for its simulator. A Mac's.
#   sizes      prints what each module adds to an application on an iPhone,
#              linked with what nothing calls left out. A Mac's.
#   linux      builds the engine as the static libraries a release has for
#              Linux, on x86_64 and aarch64 (c.sh).
#   package <dir>
#              writes the package as it is published into <dir>/package, beside
#              the two zips of the engine its manifest names by their
#              checksums, the framework's and the artifact bundle's. It needs
#              `engine` and `linux` before it, and cargo-about. A Mac's.
#   rehearse <dir>
#              lays the package `package` wrote into <dir> out in
#              target/swift-published as an application gets it, over the zips
#              themselves, with the tests and what they read of this one.
#   published  runs those tests on Linux, over the static library, with the
#              oldest Swift and the oldest glibc the package is for.
#   container <step>...
#              runs the steps in the image of the pinned Swift, on Linux.
#   `check`, the default, is engine fmt pointers vectors uncovered, and on a
#   Mac ios and sizes, on Linux threads.
#
# A step that needs no other runs whatever another said, and the run ends red
# with a list of those that failed (steps.sh). Without what
# it needs, where `engine` or `vectors` failed, a step is left out, and a
# package is written and laid out only where nothing before it failed.
#
# The Swift of Linux is SWIFT_IMAGE, which ci.yml pins by its digest. A
# Mac's is its Xcode's, which the library does not depend on: rustc writes
# every byte of it.
set -euo pipefail

cd "$(dirname "$0")/../.."
# shellcheck source=steps.sh
. .github/scripts/steps.sh

package=packages/swift
framework="${package}/CLunarlight.xcframework"
system="$(uname -s)"

rehearsal=target/swift-published
# The glibc of Amazon Linux 2, the oldest a Swift 6.2 is released for.
oldest_glibc=2.26

script() { python3 .github/scripts/swift_engine.py "$@"; }

mac() {
  if [[ "$system" != Darwin ]]; then
    echo "swift: ${1} needs a Mac" >&2
    exit 1
  fi
}

# The header beside the module map, which is all SwiftPM reads of the engine
# on Linux before it links it.
headed() { install -m 0644 bindings/c/lunarlight.h "${package}/CLunarlight/lunarlight.h"; }

engine() {
  headed
  if [[ "$system" != Darwin ]]; then
    .github/scripts/c.sh native
    return
  fi
  .github/scripts/c.sh apple
  rm -rf "$framework"
  script framework
}

fmt() {
  find "$package" -name .build -prune -o -name '*.swift' -print0 |
    xargs -0 swift format lint --strict --configuration "${package}/.swift-format"
}

vectors() {
  swift --version
  if [[ "$system" == Darwin ]]; then
    swift test --package-path "$package" --enable-code-coverage --sanitize address
    return
  fi
  linked --enable-code-coverage
}

# The tests on Linux, over the shared library, with the options of
# `swift test` it is given.
linked() {
  if [[ ! -f target/release/liblunarlight_c.so ]]; then
    echo "swift: the engine is not built; swift.sh engine builds it" >&2
    exit 1
  fi
  headed
  local libraries
  libraries="$(pwd)/target/release"
  swift test --package-path "$package" "$@" \
    -Xlinker "-L${libraries}" -Xlinker -rpath -Xlinker "$libraries"
}

# Built apart from the tests that are measured, which `uncovered` reads.
threads() {
  if [[ "$system" != Linux ]]; then
    echo "swift: threads needs Linux; a Mac has AddressSanitizer in vectors" >&2
    exit 1
  fi
  linked --sanitize thread --scratch-path "${package}/.build/threads" --filter ThreadsTests
}

uncovered() {
  local measured
  measured="$(find "${package}/.build" -path '*/codecov/*.json' -print | head -n 1)"
  if [[ -z "$measured" ]]; then
    echo "swift: no test was measured; swift.sh vectors measures them" >&2
    exit 1
  fi
  script uncovered <"$measured"
}

ios() {
  mac ios
  local platform="$1"
  cd "$package"
  xcodebuild build -quiet -scheme lunarlight-Package \
    -destination "generic/platform=${platform}" -derivedDataPath ../../target/swift-ios
}

sizes() {
  mac sizes
  local table
  table="$(script sizes)"
  printf 'What each module of the Swift package adds to an application on an iPhone, linked with what nothing calls left out:\n\n%s\n' "$table" |
    tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
}

linux() { .github/scripts/c.sh linux; }

# The notices of the crates in the engine, for every target it is built for.
notices() {
  local targets=aarch64-apple-ios,aarch64-apple-ios-sim,x86_64-apple-ios
  targets+=,aarch64-apple-darwin,x86_64-apple-darwin
  targets+=,aarch64-unknown-linux-gnu,x86_64-unknown-linux-gnu
  mkdir -p target/swift
  .github/scripts/third_party.py bindings/c/Cargo.toml "$targets" > "target/swift/NOTICE-THIRD-PARTY.txt"
}

checksum() {
  local file="$1"
  shasum -a 256 "$file" | cut -d ' ' -f 1
}

# The package as it is published: its modules without their tests, which
# read the vectors of this repository, with the licences and the notices, each
# link into this repository made absolute at TAG, or main, and the manifest
# naming each zip of the engine by its address and its checksum. The zips are
# of this repository's release, which its own token attaches them to: the
# package's repository is written with a key that pushes and does no more.
assembled() {
  mac package
  local into="${1:?usage: swift.sh package <dir>}" at="${TAG:-main}" version file
  if [[ ! -d "$framework" ]]; then
    echo "swift: the engine is not built; swift.sh engine builds it" >&2
    exit 1
  fi
  if ! compgen -G 'target/linux/*/liblunarlight_c.a' >/dev/null; then
    echo "swift: the engine is not built for Linux; swift.sh linux builds it" >&2
    exit 1
  fi
  version="$(sed -n 's/^public let version = "\(.*\)"$/\1/p' "${package}/Lunarlight/Version.swift")"
  rm -rf "$into"
  mkdir -p "${into}/package"
  notices
  script zipped >"${into}/CLunarlight.xcframework.zip"
  script bundled >"${into}/CLunarlight.artifactbundle.zip"
  .github/scripts/licences.py check "${into}"/*.zip
  while IFS= read -r -d '' file; do
    mkdir -p "${into}/package/$(dirname "$file")"
    install -m 0644 "${package}/${file}" "${into}/package/${file}"
  done < <(cd "$package" && git ls-files -z -- . ':!:tests' ':!:CLunarlight' ':!:.gitignore' ':!:.swift-format')
  .github/scripts/licences.py put "${into}/package"
  install -m 0644 target/swift/NOTICE-THIRD-PARTY.txt "${into}/package/NOTICE-THIRD-PARTY.txt"
  # A checksum is what `swift package compute-checksum` prints of a zip.
  script manifest "https://github.com/nightworksio/lunarlight/releases/download/v${version}" \
    "$(checksum "${into}/CLunarlight.xcframework.zip")" \
    "$(checksum "${into}/CLunarlight.artifactbundle.zip")" >"${into}/package/Package.swift"
  while IFS= read -r -d '' file; do
    sed -E -i.bak 's#\]\((\.\./)+#](https://github.com/nightworksio/lunarlight/blob/'"${at}"'/#g' "$file"
    rm -f "${file}.bak"
  done < <(find "${into}/package" -name README.md -print0)
  # SwiftPM reads the manifest, and fetches nothing to do so.
  swift package --package-path "${into}/package" dump-package >/dev/null
  echo "swift: the package is in ${into}/package, and the zips of its engine beside it"
}

# The tests find the vectors from where they lie, so the package lies here as
# it does in this repository.
rehearse() {
  local from="${1:?usage: swift.sh rehearse <dir>}" into="${rehearsal}/packages/swift" shared
  rm -rf "$rehearsal"
  mkdir -p "$into"
  cp -R "${from}/package/." "$into"
  cp "${from}"/*.zip "$into"
  cp -R "${package}/tests" "${into}/tests"
  for shared in Cargo.toml crates vectors; do ln -s "$(pwd)/${shared}" "${rehearsal}/${shared}"; done
  script rehearsed <"${from}/package/Package.swift" >"${into}/Package.swift"
}

published() {
  local glibc
  glibc="$(getconf GNU_LIBC_VERSION 2>/dev/null || true)"
  if [[ "$glibc" != "glibc ${oldest_glibc}" ]]; then
    echo "swift: the package is held to glibc ${oldest_glibc}, and this system has ${glibc:-none}" >&2
    exit 1
  fi
  swift --version
  swift test --package-path "${rehearsal}/packages/swift"
}

# The steps in the pinned image, as the user who runs them and at the path
# this checkout has, which the coverage and the tests name files by.
contained() {
  local image="${SWIFT_IMAGE:-}"
  if [[ -z "$image" ]]; then
    image="$(sed -n 's/^ *SWIFT_IMAGE: *//p' .github/workflows/ci.yml)"
  fi
  docker run --rm --user "$(id -u):$(id -g)" --env HOME=/tmp \
    --volume "$(pwd):$(pwd)" --workdir "$(pwd)" "$image" .github/scripts/swift.sh "$@"
}

# after <needed>... <step>: runs the step where none it needs failed.
after() {
  local name="${*: -1}" needed
  for needed in "${@:1:$#-1}"; do
    if ! passed "$needed"; then
      echo "swift: ${name} is left out, as it needs ${needed}, which failed"
      return
    fi
  done
  if [[ "$name" == ios ]]; then
    try "ios, on a device" ios "iOS"
    try "ios, in the simulator" ios "iOS Simulator"
  else
    try "$name" "$name"
  fi
}

if [[ "$#" -eq 0 ]]; then
  set -- check
fi
while [[ "$#" -gt 0 ]]; do
  echo "swift: $1"
  case "$1" in
    check)
      shift
      set -- engine fmt pointers vectors uncovered "$@"
      if [[ "$system" == Darwin ]]; then set -- "$@" ios sizes; else set -- "$@" threads; fi
      ;;
    container)
      shift
      try container contained "$@"
      tried swift
      exit
      ;;
    package)
      tried swift
      assembled "${2:-}"
      shift 2
      ;;
    pointers)
      try pointers script pointers
      shift
      ;;
    rehearse)
      tried swift
      rehearse "${2:-}"
      shift 2
      ;;
    engine | fmt | linux | published)
      after "$1"
      shift
      ;;
    vectors | threads | ios | sizes)
      after engine "$1"
      shift
      ;;
    uncovered)
      after engine vectors uncovered
      shift
      ;;
    *)
      echo "swift: there is no step $1; swift.sh names them" >&2
      exit 2
      ;;
  esac
done
tried swift
