#!/usr/bin/env bash
# Builds what a release attaches, by default, which is every component each
# carries (ADR-0011), and attaches it to the release of TAG with gh. A
# variant is built by hand instead: `just ext redact,webhook`, `just wasm
# redact`.
#
#   release.sh ext    ext-lunarlight for the PHP on the PATH, as the archive
#                     PIE downloads for this PHP, machine and C library:
#                     php_lunarlight-<tag>_php<8.4|8.5>-<arm64|x86_64>-<darwin|linux>-<glibc|musl|bsdlibc>.zip
#   release.sh wasm   the module and its glue, as lunarlight-wasm-<tag>.tar.gz
#
# It needs TAG, the release's tag, and GH_TOKEN, a token that may write to
# the release, and what bindings/php/build.sh or bindings/wasm/build.sh
# needs. With DRY_RUN=1 it builds and packs, and says what it would attach.
set -euo pipefail

cd "$(dirname "$0")/../.."

what="${1:?usage: release.sh <ext|wasm>}"
tag="${TAG:?TAG names the release to attach to}"
out="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/lunarlight-release"
rm -rf "$out"
mkdir -p "$out"

case "$what" in
  ext)
    built="$(bindings/php/build.sh default)"
    php_version="$(php -r 'echo PHP_MAJOR_VERSION . "." . PHP_MINOR_VERSION;')"
    case "$(uname -m)" in
      x86_64 | amd64) arch=x86_64 ;;
      arm64 | aarch64) arch=arm64 ;;
      *)
        echo "release: PIE names no archive for a $(uname -m) machine" >&2
        exit 1
        ;;
    esac
    case "$(uname -s)" in
      Linux)
        os=linux
        if ldd --version 2>&1 | grep -qi musl; then libc=musl; else libc=glibc; fi
        ;;
      Darwin)
        os=darwin
        libc=bsdlibc
        ;;
      *)
        echo "release: ext-lunarlight is built for Linux and macOS alone" >&2
        exit 1
        ;;
    esac
    archive="${out}/php_lunarlight-${tag}_php${php_version}-${arch}-${os}-${libc}.zip"
    (cd "$built" && zip -q -X "$archive" lunarlight.so)
    ;;
  wasm)
    built="$(bindings/wasm/build.sh default)"
    archive="${out}/lunarlight-wasm-${tag}.tar.gz"
    tar -czf "$archive" -C "$built" .
    ;;
  *)
    echo "release: there is nothing called ${what} to release; name ext or wasm" >&2
    exit 2
    ;;
esac

if [[ "${DRY_RUN:-}" == 1 ]]; then
  echo "release: would attach ${archive} to ${tag}"
  exit 0
fi
gh release upload "$tag" "$archive" --clobber
echo "release: attached $(basename "$archive") to ${tag}"
