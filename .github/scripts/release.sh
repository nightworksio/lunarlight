#!/usr/bin/env bash
# Builds what a release attaches, by default, which is every component each
# carries (ADR-0011), and attaches it to the release of TAG with gh. A
# variant is built by hand instead: `just ext redact,webhook`, `just wasm
# redact`.
#
#   release.sh ext    ext-lunarlight for the PHP on the PATH, as the archive
#                     PIE downloads for this PHP, machine, C library and
#                     thread safety:
#                     php_lunarlight-<tag>_php<8.4|8.5>-<arm64|x86_64>-<darwin|linux>-<glibc|musl|bsdlibc>[-zts].zip
#   release.sh wasm   the module and its glue, as lunarlight-wasm-<tag>.tar.gz
#
# It needs TAG, the release's tag, and GH_TOKEN, a token that may write to
# the release, what bindings/php/build.sh or bindings/wasm/build.sh needs,
# and the cargo-about .github/scripts/install-tool.sh installs. With DRY_RUN=1 it builds and packs, and says what it would attach.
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
    # A PHP built thread-safe (ZTS) loads only an extension built against one,
    # and PIE asks for its archive by `-zts` after the C library.
    zts=""
    if [[ "$(php -r 'echo PHP_ZTS;')" == 1 ]]; then zts=-zts; fi
    # The name PIE looks for (php/pie, src/Platform/PrePackagedBinaryAssetName.php):
    # `php_<extension>-<version>_php<major.minor>-<arch>-<os>-<libc>[-zts].zip`, all
    # in lower case. Its <version> is the Composer package's pretty version, which
    # for a release is its tag as written, `v` and all: PIE asks GitHub for the
    # release by the same string (src/Downloading/GithubPackageReleaseAssets.php,
    # `/releases/tags/<version>`), so only the tag itself finds the release.
    name="php_lunarlight-${tag}_php${php_version}-${arch}-${os}-${libc}${zts}.zip"
    archive="${out}/$(printf '%s' "$name" | tr '[:upper:]' '[:lower:]')"
    # PIE installs the library alone, and leaves the licences in the archive.
    .github/scripts/licences.py put "$built"
    .github/scripts/third_party.py bindings/php/Cargo.toml "$(rustc --print host-tuple)" > "${built}/NOTICE-THIRD-PARTY.txt"
    (cd "$built" && zip -q -X "$archive" lunarlight.so LICENSE-APACHE LICENSE-MIT NOTICE.md NOTICE-THIRD-PARTY.txt)
    ;;
  wasm)
    built="$(bindings/wasm/build.sh default)"
    archive="${out}/lunarlight-wasm-${tag}.tar.gz"
    .github/scripts/licences.py put "$built"
    .github/scripts/third_party.py bindings/wasm/Cargo.toml wasm32-unknown-unknown > "${built}/NOTICE-THIRD-PARTY.txt"
    tar -czf "$archive" -C "$built" .
    ;;
  *)
    echo "release: there is nothing called ${what} to release; name ext or wasm" >&2
    exit 2
    ;;
esac

.github/scripts/licences.py check "$archive"

# The archive, for the step that attests where it was built.
if [[ -n "${GITHUB_OUTPUT:-}" ]]; then
  echo "archive=${archive}" >> "$GITHUB_OUTPUT"
fi
if [[ "${DRY_RUN:-}" == 1 ]]; then
  echo "release: would attach ${archive} to ${tag}"
  exit 0
fi
gh release upload "$tag" "$archive" --clobber
echo "release: attached $(basename "$archive") to ${tag}"
