#!/usr/bin/env bash
# Every tracked file within the line cap. Exit 0 when all are, 1 naming each
# that is not. A lockfile is written by its tool, an image has no lines, a
# vector holds whatever bytes its case needs, a table under a `data/` is
# written by the script beside it, a fixture is what a test is handed as
# it was published, a project in examples/ci is one kit.yml holds the
# kit to, the C header is what cbindgen writes from the crate, which
# `c.sh header` holds it to, and a crate's tables.json is what its tables
# test writes from the crate's constants, so none of those is counted.
set -euo pipefail

cd "$(dirname "$0")/../.."

cap=1000
over=0
while IFS= read -r -d '' file; do
  case "$file" in
    *.lock | */package-lock.json | package-lock.json | */pnpm-lock.yaml) continue ;;
    # The data every tool leaves out alike (test_data.py).
    vectors/*/* | */fixtures/* | examples/ci/*) continue ;;
    */data/*.txt) continue ;;
    # cbindgen writes it, one declaration for each function of the crate.
    bindings/c/lunarlight.h) continue ;;
    # The tables test writes it, one line for each value the twins read.
    crates/*/tables.json) continue ;;
    *.png | *.jpg | *.jpeg | *.gif | *.ico | *.svg | *.webp) continue ;;
    *) ;;
  esac
  [[ -f "$file" ]] || continue
  # macOS pads the count with spaces, and the arithmetic drops them.
  lines=$(($(wc -l < "$file")))
  if [[ "$lines" -gt "$cap" ]]; then
    echo "::error file=${file}::${file} has ${lines} lines; the cap is ${cap}"
    over=1
  fi
done < <(git ls-files -z)
exit "$over"
