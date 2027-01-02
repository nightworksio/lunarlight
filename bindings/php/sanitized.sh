#!/usr/bin/env bash
# Runs the suite of ext-lunarlight under the address sanitizer, which tells of
# memory read or written after it was let go of, past its end, or never let go
# of: what the extension holds over PHP's memory and PHP over the extension's,
# where a fatal error leaves a call, a fiber is dropped, or an object outlives
# what it was made from. No other test sees one that happens to read what was
# there.
#
# The sanitizer's runtime has to be the first in the process, and PHP as it is
# packaged loads an extension apart from it (RTLD_DEEPBIND), which the runtime
# refuses. So PHP is built here from php.net's source with the sanitizer in it
# (php_source, toolchain.sh), which tells it of a fiber's stack too, and the
# extension by the nightly toolchain with `-Zsanitizer=address`, for a target
# named outright, so that no build script is built with it.
#
# PHP hands out memory from pages of its own, where the sanitizer sees nothing,
# so each request for memory is one of `malloc` (USE_ZEND_ALLOC), and is counted
# (USE_TRACKED_ALLOC), which holds PHP to its memory limit and lets go of what a
# fatal error left, as PHP's own allocator does at a request's end.
#
# Every process writes what the sanitizer tells to a file, as a test starts a
# PHP of its own and may not read what it says, and any file fails the run. Two
# plants come first (tests/planted/after_free.rs), a read of Rust's memory and
# one of PHP's after it was let go of: where either is not told of, the suite
# would tell of nothing either, and the run fails. What PHP itself leaves at its
# end is named in tests/leaks.supp.
#
# usage: sanitized.sh --php <minor> <nts|zts> <directory>   builds that PHP
#        sanitized.sh <directory>                           runs the suite with it
#
# It runs on Linux on x86-64, and needs clang with its sanitizers' runtime, what
# PHP's extensions are built with, what library.sh needs, and the toolchain
# nightly.sh pins. `CLANG` names the clang, `clang` where it is unset.
set -euo pipefail

cd "$(dirname "$0")/../.."
# shellcheck source=toolchain.sh
. bindings/php/toolchain.sh

clang="${CLANG:-clang}"
host=x86_64-unknown-linux-gnu

usage() {
  echo "usage: sanitized.sh --php <minor> <nts|zts> <directory> | sanitized.sh <directory>" >&2
  exit 2
}

# What the sanitizer is told of everything but the suite: what configure, a
# build and a plant leave at their end is none of the extension's.
quiet=allocator_may_return_null=1:detect_leaks=0
export ASAN_OPTIONS="$quiet"

# PHP with the sanitizer in it, and what the suite, PHPUnit and the adapters'
# frameworks ask of it.
builds() {
  local minor="$1" threads="$2" into="$3" scratch source safe=()
  case "$threads" in
    nts) ;;
    zts) safe=(--enable-zts) ;;
    *) usage ;;
  esac
  mkdir -p "$into"
  into="$(cd "$into" && pwd)"
  scratch="$(mktemp -d)"
  source="$(php_source "$minor" "$scratch")"
  mkdir "${scratch}/php"
  tar xJf "$source" -C "${scratch}/php" --strip-components=1
  if ! (cd "${scratch}/php" &&
    CC="$clang" CXX="${clang/clang/clang++}" CFLAGS="-O1 -g" CXXFLAGS="-O1 -g" ./configure --prefix="$into" \
      --disable-all --disable-cgi --disable-phpdbg --enable-cli --enable-address-sanitizer ${safe[@]+"${safe[@]}"} \
      --with-libxml --enable-dom --enable-simplexml --enable-xml --enable-xmlreader --enable-xmlwriter \
      --enable-ctype --enable-fileinfo --enable-filter --enable-intl --enable-mbstring --disable-mbregex \
      --enable-pcntl --enable-phar --enable-posix --enable-session --enable-tokenizer \
      --with-iconv --with-openssl --with-sodium --with-zlib &&
    make -j"$(nproc)" && make install) > "${scratch}/said" 2>&1; then
    tail -n 80 "${scratch}/said" >&2
    exit 1
  fi
  rm -rf "$scratch"
}

# Whether the sanitizer tells of a read of `of`'s memory after it was let go of,
# and where it does not, all there is to read of why: what PHP said as it
# loaded the plant, how it ended, and what was written.
told() {
  local of="$1" into="${scratch}/planted-${1}" status=0 file
  mkdir "$into"
  rustc "+${toolchain}" --edition 2024 --crate-type cdylib --crate-name planted --target "$host" \
    -Zsanitizer=address --check-cfg 'cfg(of, values("rust", "php"))' --cfg "of=\"${of}\"" \
    -o "${into}/planted.so" bindings/php/tests/planted/after_free.rs
  ASAN_OPTIONS="${quiet}:log_path=${into}/told" php -n -d display_errors=1 -d display_startup_errors=1 \
    -d "extension=${into}/planted.so" -r '' > "${into}/said" 2>&1 || status=$?
  # grep reads the files itself: of a pipe it would close its end at the first
  # match, and what filled it would fail the pipeline.
  if ! grep -qs 'heap-use-after-free' "${into}"/told.*; then
    {
      echo "php: the sanitizer told nothing of a read of ${of}'s memory after it was let go of, so it would tell nothing of the suite's"
      echo "php: PHP exited with ${status}, and said:"
      cat "${into}/said"
      echo "php: the files there are:"
      ls -l "$into"
      for file in "${into}"/told.*; do
        [[ -f "$file" ]] || continue
        echo "php: ${file##*/} says:"
        cat "$file"
      done
    } >&2
    exit 1
  fi
}

if [[ "${1:-}" == --php ]]; then
  [[ "$#" -eq 4 ]] || usage
  builds "$2" "$3" "$4"
  exit
fi
[[ "$#" -eq 1 && "$1" != -* && -x "$1/bin/php" ]] || usage

# What the suite is run by is installed by the PHP of the machine, which is as
# quick as one is.
bindings/php/tests/tools.sh >/dev/null
bindings/php/tests/tools.sh packages/php/lunarlight >/dev/null

PATH="$(cd "$1/bin" && pwd):${PATH}"
export PATH
toolchain="$(.github/scripts/nightly.sh)"
scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT

export USE_ZEND_ALLOC=0 USE_TRACKED_ALLOC=1
# A library PHP let go of at its end leaves a report with no names.
export ZEND_DONT_UNLOAD_MODULES=1
ASAN_SYMBOLIZER_PATH="${ASAN_SYMBOLIZER_PATH:-$("$clang" -print-prog-name=llvm-symbolizer)}"
export ASAN_SYMBOLIZER_PATH

told rust
told php

# The library of cargo's dev profile, whose debug assertions carry what the
# tests of a fatal error ask of it.
RUSTFLAGS="-Zsanitizer=address" cargo "+${toolchain}" build --locked --manifest-path bindings/php/Cargo.toml \
  --lib --target "$host"
built="${CARGO_TARGET_DIR:-bindings/php/target}/${host}/debug/liblunarlight.so"
LUNARLIGHT_PHP_EXTENSION="$(cd "$(dirname "$built")" && pwd)/$(basename "$built")"
export LUNARLIGHT_PHP_EXTENSION

# What PHPUnit keeps to its end is let go of by then, so that an object that is
# not is the extension's leak, and no list of PHP's functions hides one. PHP
# reads the setting beside those it was built with; a PHP a test starts reads
# none.
mkdir "${scratch}/settings"
echo "auto_prepend_file=${PWD}/bindings/php/tests/ended.php" > "${scratch}/settings/ended.ini"
export PHP_INI_SCAN_DIR=":${scratch}/settings"

export ASAN_OPTIONS="allocator_may_return_null=1:detect_leaks=1:log_path=${scratch}/told"
export LSAN_OPTIONS="suppressions=${PWD}/bindings/php/tests/leaks.supp:print_suppressions=0"
status=0
bindings/php/vectors.sh || status=$?
for file in "${scratch}"/told.*; do
  [[ -f "$file" ]] || continue
  echo "php: the sanitizer told of this:" >&2
  cat "$file" >&2
  status=1
done
exit "$status"
