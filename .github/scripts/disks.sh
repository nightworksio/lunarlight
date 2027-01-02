#!/usr/bin/env bash
# The tests of files and claims on the formats an external drive has, each on
# an image of its own that is mounted for them: exFAT, where macOS has neither
# hard links nor a rename that refuses to replace, and FAT32, where it has that
# rename alone. Which calls those are is Apple's to say and not a test's stub.
#
# It is macOS's alone. The images are a few megabytes, and are detached and
# taken away however it ends. The tests are ignored in the suite, and are held
# to the count below, as a filter that found none would pass.
#
# usage: disks.sh
set -euo pipefail

cd "$(dirname "$0")/../.."
[[ "$(uname)" == Darwin ]] || { echo "disks: it mounts images as macOS does" >&2; exit 2; }

made="$(mktemp -d)"
taken_away() {
  local disk
  for disk in exfat fat32; do
    [[ -d "$made/$disk" ]] && hdiutil detach -quiet -force "$made/$disk" || true
  done
  rm -rf "$made"
}
trap taken_away EXIT

mounted() {
  local name="$1" size="$2" format="$3"
  mkdir "$made/$name"
  hdiutil create -quiet -size "$size" -fs "$format" -volname LUNARLIGHT "$made/$name.dmg"
  hdiutil attach -quiet -nobrowse -mountpoint "$made/$name" "$made/$name.dmg"
}
mounted exfat 8m ExFAT
# FAT32 takes no smaller disk.
mounted fat32 40m "MS-DOS FAT32"

said="$(LUNARLIGHT_TEST_EXFAT="$made/exfat" LUNARLIGHT_TEST_FAT32="$made/fat32" \
  cargo test --locked --no-fail-fast -p lunarlight-files-std -p lunarlight-claim-std --test disks -- --ignored | tee /dev/stderr)"
[[ "$(grep -c '^test disks::.* ok$' <<<"$said")" == 5 ]] ||
  { echo "disks: the five tests of the disks did not all run" >&2; exit 1; }
