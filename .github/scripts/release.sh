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
#   release.sh wasm   the module and its glue, as lunarlight-wasm-<tag>.tar.gz,
#                     and as the package npm takes (bindings/wasm/npm.sh)
#   release.sh auth   @nightworksio/lunarlight-auth and
#   release.sh web    @nightworksio/lunarlight-web, the packages an
#                     application installs whole (bindings/wasm/bundle.sh),
#                     at the tag's version, as the tarball npm packs:
#                     nightworksio-lunarlight-<auth|web>-<version>.tgz.
#                     An application installs it by its address on the
#                     release, and its lockfile keeps its integrity.
#
# Each is attached once and never replaced (attach.sh --once): what a release
# holds is what it was first given, whichever run is started again.
#
# It needs TAG, the release's tag, and GH_TOKEN, a token that may write to
# the release, what bindings/php/build.sh or bindings/wasm/bundle.sh needs,
# and the cargo-about .github/scripts/install-tool.sh installs; for an archive
# of the extension on Linux, docker too (bindings/php/oldest.sh). With
# DRY_RUN=1 it builds and packs, and says what it would attach; a bundle
# of a run that is no release's keeps the version its package.json says.
set -euo pipefail

cd "$(dirname "$0")/../.."

what="${1:?usage: release.sh <ext|wasm|auth|web>}"
tag="${TAG:?TAG names the release to attach to}"
out="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/lunarlight-release"
rm -rf "$out"
mkdir -p "$out"

case "$what" in
  ext)
    # An archive for Linux loads on an older glibc than the runner's.
    if [[ "$(uname -s)" == Linux ]]; then
      export LUNARLIGHT_OLDEST_GLIBC=1
    fi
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
    # The same build as the package npm takes, at the release's version.
    version=()
    if [[ "${DRY_RUN:-}" != "1" ]]; then
      version=("${tag#v}")
    fi
    written="$(bindings/wasm/npm.sh "$built" ${version[@]+"${version[@]}"})"
    package="$(bindings/wasm/bundle-pack.sh wasm "$written" ${version[@]+"${version[@]}"})"
    .github/scripts/licences.py check "$package"
    if [[ -n "${GITHUB_OUTPUT:-}" ]]; then
      echo "package=${package}" >> "$GITHUB_OUTPUT"
    fi
    ;;
  auth | web)
    # The release's version, from its tag, as the train makes it; a run
    # that is no release's builds the package as its package.json says.
    version=()
    if [[ "$tag" =~ ^v([0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?)$ ]]; then
      version=("${BASH_REMATCH[1]}")
    elif [[ "${DRY_RUN:-}" != 1 ]]; then
      echo "release: ${tag} is no v<version> tag, so it names no version of @nightworksio/lunarlight-${what}" >&2
      exit 1
    fi
    built="$(bindings/wasm/bundle.sh "$what" ${version[@]+"${version[@]}"})"
    archive="$(bindings/wasm/bundle-pack.sh "$what" "$built" ${version[@]+"${version[@]}"})"
    ;;
  *)
    echo "release: there is nothing called ${what} to release; name ext, wasm, auth or web" >&2
    exit 2
    ;;
esac

.github/scripts/licences.py check "$archive"
# What does not load on the oldest glibc an archive is promised on is attached
# nowhere.
if [[ "${LUNARLIGHT_OLDEST_GLIBC:-}" == 1 ]]; then
  bindings/php/oldest.sh "$archive"
fi

# The archive, for the step that attests where it was built.
if [[ -n "${GITHUB_OUTPUT:-}" ]]; then
  echo "archive=${archive}" >> "$GITHUB_OUTPUT"
fi
if [[ "${DRY_RUN:-}" == 1 ]]; then
  echo "release: would attach ${archive} to ${tag}"
  exit 0
fi
.github/scripts/attach.sh --once "$archive"
