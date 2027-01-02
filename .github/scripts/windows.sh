#!/usr/bin/env bash
# The crates whose code on Windows is another than on Unix, tested and read
# by clippy there, in ci's `windows` job. No other job builds them for a
# platform that is not Unix, so every warning is an error here too.
#
# usage: windows.sh test|clippy
#
# lunarlight-files-std walks a directory there with each step looked at
# before it is taken, which is what ships for a platform that is not Unix,
# and which Unix builds for its tests alone. So the suite holds that way to
# what a test answers in the platform's place, and this run to what Windows
# itself answers: a link, a junction, a link that points at nothing, a name
# that is a device's or a stream's.
#
# Its two ways of giving a name are proven there as well, by the tests of
# looked/more.rs and looked/aside.rs: a hard link and the old name taken away,
# and an empty file or directory that takes the name first and is renamed over.
# Each runs over the runner's own disk, both ways, for files and directories.
#
# lunarlight-claim-std tells by a lock on a file whether a process lives, and
# Windows' locks are other calls than Unix's. Its tests run processes that
# take turns at one claim, and end one that holds it.
#
# lunarlight-daemon-std installs a program with Task Scheduler, asks after it
# and removes it again, which nothing but Windows can say it does.
#
# lunarlight-open starts another program there to open a page. No test of
# its opens a browser.
#
# lunarlight-prompt turns the console's echo off there for a secret, by its
# mode, where Unix sets a terminal's. Its tests there ask on streams that are
# no console.
#
# lunarlight-stop-tokio waits there for ctrl-c alone, and lunarlight-mcp-tokio
# reads and writes a program's streams as they are, without taking them.
set -euo pipefail

cd "$(dirname "$0")/../.."

crates=(
  lunarlight-claim-std
  lunarlight-daemon-std
  lunarlight-files-std
  lunarlight-mcp-tokio
  lunarlight-open
  lunarlight-prompt
  lunarlight-stop-tokio
)
named=()
for crate in "${crates[@]}"; do
  named+=(-p "$crate")
done

case "${1:-}" in
  test) cargo test --locked "${named[@]}" --all-features --no-fail-fast ;;
  clippy) cargo clippy --locked "${named[@]}" --all-features --keep-going --all-targets -- -D warnings ;;
  *)
    echo "usage: windows.sh test|clippy" >&2
    exit 2
    ;;
esac
