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
files=()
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
  # awk reads an argument like `a=b` as an assignment, and a path never so.
  files+=("./$file")
done < <(git ls-files -z)
[[ "${#files[@]}" -gt 0 ]] || exit 0
# One awk counts every file it is handed, since a process for each of some
# thousands is minutes on a loaded machine. FNR ends at a file's own count.
printf '%s\0' "${files[@]}" | xargs -0 awk -v cap="$cap" '
  FNR == cap + 1 { over = 1; long[FILENAME] = 1 }
  { count[FILENAME] = FNR }
  END {
    for (file in long)
      printf "::error file=%s::%s has %d lines; the cap is %d\n", substr(file, 3), substr(file, 3), count[file], cap
    exit over
  }' || exit 1
