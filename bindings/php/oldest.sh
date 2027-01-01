#!/usr/bin/env bash
# Loads a release's archives for Linux on the oldest system they are
# promised to load on: each in a PHP of its own minor version and thread
# safety, built from php.net's source in manylinux2014's image, whose glibc
# is OLDEST_GLIBC (toolchain.sh) and which has no such PHP of its own. The
# extension is loaded, says its version and answers once.
#
# The image is pinned by its digest, and each source by its SHA-256 as
# php.net says it. A newer patch of a PHP loads what this one does, as the
# API an extension is built against is the minor version's.
#
# It needs docker, and a machine of the archives' processor.
#
# usage: oldest.sh <archive>...
set -euo pipefail

cd "$(dirname "$0")/../.."
# shellcheck source=toolchain.sh
. bindings/php/toolchain.sh

[[ "$#" -gt 0 ]] || {
  echo "usage: oldest.sh <archive>..." >&2
  exit 2
}

# What runs in the image: PHP with nothing but what it always has, and the
# extension in it.
# shellcheck disable=SC2016 # the variables of the shell in the image
inside='
  set -euo pipefail
  said="$(getconf GNU_LIBC_VERSION)"
  if [[ "$said" != "glibc ${OLDEST_GLIBC}" ]]; then
    echo "php: the image has ${said}, and the archives are promised on glibc ${OLDEST_GLIBC}" >&2
    exit 1
  fi
  mkdir /tmp/php && tar xJf /given/php.tar.xz -C /tmp/php --strip-components=1 && cd /tmp/php
  threads=()
  if [[ "$ZTS" == 1 ]]; then threads=(--enable-zts); fi
  ./configure --disable-all --disable-cgi --disable-phpdbg --enable-cli ${threads[@]+"${threads[@]}"} > /tmp/said 2>&1 \
    && make -j"$(nproc)" >> /tmp/said 2>&1 || { tail -n 60 /tmp/said >&2; exit 1; }
  if [[ "$(sapi/cli/php -n -r "echo (int) PHP_ZTS;")" != "$ZTS" ]]; then
    echo "php: the PHP built for the archive is of another thread safety" >&2
    exit 1
  fi
  sapi/cli/php -n -d display_startup_errors=1 -d extension=/given/lunarlight.so /given/loads.php
'

scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT
for archive in "$@"; do
  name="$(basename "$archive")"
  if [[ ! "$name" =~ _php([0-9]+\.[0-9]+)-(x86_64|arm64)-linux-glibc(-zts)?\.zip$ ]]; then
    echo "php: ${name} is no archive of the extension for Linux" >&2
    exit 2
  fi
  minor="${BASH_REMATCH[1]}" arch="${BASH_REMATCH[2]}" zts=0
  if [[ -n "${BASH_REMATCH[3]:-}" ]]; then zts=1; fi
  case "$minor" in
    8.4) php=8.4.29 sha256=f9b561a9990affaf48d0bec376a6b8c15c3324db0eac178b2a90a31bd285db47 ;;
    8.5) php=8.5.14 sha256=1aa2b57cb65747377cb76c54c21780b6fb5b1906af431f8e2812e5ab3435e17e ;;
    *)
      echo "php: no source of PHP ${minor} is pinned here to load ${name} in" >&2
      exit 1
      ;;
  esac
  case "$arch" in
    x86_64) image=quay.io/pypa/manylinux2014_x86_64:2026.12.19-1@sha256:f3ba30ce0e39cd5ace96fe94e47cb9c4218e99eb1bb51610ae7a13554759d6cd ;;
    *) image=quay.io/pypa/manylinux2014_aarch64:2026.12.19-1@sha256:9ca301a3e225feaec0fb59af402586a512dbf89d1c0db74984a7c9b60d20d1a0 ;;
  esac
  given="${scratch}/${name%.zip}"
  mkdir "$given"
  source="${scratch}/php-${php}.tar.xz"
  if [[ ! -f "$source" ]]; then
    curl -sSfL --proto '=https' --tlsv1.2 --retry 3 --retry-delay 2 --retry-all-errors -o "$source" \
      "https://www.php.net/distributions/php-${php}.tar.xz"
  fi
  if [[ "$(shasum -a 256 "$source" | cut -d ' ' -f 1)" != "$sha256" ]]; then
    echo "php: the source of PHP ${php} is not the one pinned" >&2
    exit 1
  fi
  ln "$source" "${given}/php.tar.xz"
  unzip -q "$archive" lunarlight.so -d "$given"
  cp bindings/php/tests/loads.php "$given/"
  chmod -R a+rX "$scratch"
  docker run --rm --network none --env ZTS="$zts" --env OLDEST_GLIBC="$OLDEST_GLIBC" --volume "${given}:/given:ro" \
    "$image" bash -c "$inside"
  echo "php: ${name} loads in PHP ${php} on glibc ${OLDEST_GLIBC}"
done
