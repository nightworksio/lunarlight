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
#   package <dir>
#              writes the package as it is published into <dir>, beside the
#              zip of the engine its manifest names by its checksum. A Mac's.
#   container <step>...
#              runs the steps in the image of the pinned Swift, on Linux.
#   `check`, the default, is engine fmt pointers vectors uncovered, and on a
#   Mac ios and sizes, on Linux threads.
#
# The Swift of Linux is SWIFT_IMAGE, which ci.yml pins by its digest. A
# Mac's is its Xcode's, which the library does not depend on: rustc writes
# every byte of it.
set -euo pipefail

cd "$(dirname "$0")/../.."

package=packages/swift
framework="${package}/CLunarlight.xcframework"
system="$(uname -s)"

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
  local platform
  for platform in "iOS" "iOS Simulator"; do
    (cd "$package" && xcodebuild build -quiet -scheme lunarlight-Package \
      -destination "generic/platform=${platform}" -derivedDataPath ../../target/swift-ios)
  done
}

sizes() {
  mac sizes
  local table
  table="$(script sizes)"
  printf 'What each module of the Swift package adds to an application on an iPhone, linked with what nothing calls left out:\n\n%s\n' "$table" |
    tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
}

# The package as it is published: its modules without their tests, which
# read the vectors of this repository, with the licence and the notice, each
# link into this repository made absolute at TAG, or main, and the manifest
# naming the engine by its address and its checksum.
assembled() {
  mac package
  local into="${1:?usage: swift.sh package <dir>}" at="${TAG:-main}" version checksum file
  if [[ ! -d "$framework" ]]; then
    echo "swift: the engine is not built; swift.sh engine builds it" >&2
    exit 1
  fi
  version="$(sed -n 's/^public let version = "\(.*\)"$/\1/p' "${package}/Lunarlight/Version.swift")"
  rm -rf "$into"
  mkdir -p "${into}/package"
  script zipped >"${into}/CLunarlight.xcframework.zip"
  # What `swift package compute-checksum` prints of it.
  checksum="$(shasum -a 256 "${into}/CLunarlight.xcframework.zip" | cut -d ' ' -f 1)"
  while IFS= read -r -d '' file; do
    mkdir -p "${into}/package/$(dirname "$file")"
    install -m 0644 "${package}/${file}" "${into}/package/${file}"
  done < <(cd "$package" && git ls-files -z -- . ':!:tests' ':!:.gitignore' ':!:.swift-format')
  install -m 0644 bindings/c/lunarlight.h "${into}/package/CLunarlight/lunarlight.h"
  for file in LICENSE* NOTICE.md; do install -m 0644 "$file" "${into}/package/${file}"; done
  script manifest \
    "https://github.com/nightworksio/lunarlight-swift/releases/download/${version}/CLunarlight.xcframework.zip" \
    "$checksum" >"${into}/package/Package.swift"
  while IFS= read -r -d '' file; do
    sed -E -i.bak 's#\]\((\.\./)+#](https://github.com/nightworksio/lunarlight/blob/'"${at}"'/#g' "$file"
    rm -f "${file}.bak"
  done < <(find "${into}/package" -name README.md -print0)
  # SwiftPM reads the manifest, and fetches nothing to do so.
  swift package --package-path "${into}/package" dump-package >/dev/null
  echo "swift: the package is in ${into}/package, and its engine, ${checksum}, beside it"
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
      contained "$@"
      exit
      ;;
    package)
      assembled "${2:-}"
      shift 2
      ;;
    pointers)
      script pointers
      shift
      ;;
    engine | fmt | vectors | threads | uncovered | ios | sizes)
      "$1"
      shift
      ;;
    *)
      echo "swift: there is no step $1; swift.sh names them" >&2
      exit 2
      ;;
  esac
done
