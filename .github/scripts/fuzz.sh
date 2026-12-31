#!/usr/bin/env bash
# Runs fuzz targets for a short while, one after the other, and fails when
# any of them found an input its target does not hold: a panic, a
# sanitizer's finding, or an input that takes longer than `slowest` seconds,
# since nothing here may take long over what a stranger sends. A target that
# never started, or that ran no input in its time, fails too: a run that
# tested nothing has not passed, and libFuzzer's last line, `Done <n> runs`,
# says how many it ran.
#
# The targets are the [[bin]] entries of fuzz/Cargo.toml, so the next one is
# run without being added here. They are built once, before the first runs.
# A target named `<component>_<what>` is given the dictionary
# fuzz/<component>.dict where there is one. Every target runs even after
# one has failed, the inputs found are left in fuzz/artifacts, and where
# GITHUB_STEP_SUMMARY names a file, a table of what each target ran is
# written to it.
#
# It needs a nightly toolchain, which the sanitizer's flags ask for, and
# cargo-fuzz. FUZZ_TOOLCHAIN names the toolchain, `nightly` where it is
# unset, which is the machine's own; CI names the day nightly.sh pins.
#
# usage: fuzz.sh [<seconds>] [--shard <index>/<count>] [--since <commit>] [--within <seconds>]
#                [--whole] [--finds <directory>] [--list]
#   --within is a deadline that many seconds after the script starts, which
#   building the targets counts against. What is left after the build is
#   shared among the targets not yet run, each time one is to start: each
#   runs no longer than <seconds> and, where <seconds> is longer, no
#   shorter than `fewest`. A target is started only where its run, at the
#   most it can take, ends before the deadline, and each run is held to that
#   most by `timeout` where the system has it (GNU coreutils; Linux does). A
#   target the time did not reach is named, and fails nothing: the nightly
#   run takes every target.
#   --whole is that nightly run's: each target runs for all of <seconds> or
#   is not started, and one the deadline did not reach fails the run, since
#   no later run would take it.
#   --finds is that run's too, whose finds no change brought: a target that
#   found an input fails nothing, and what night_finds.py opens an issue from
#   is kept in <directory>/<target>: the input, `log`, what the run said, and
#   `again`, whether the input failed when it was run a second time, alone.
#   An input that took too long the first time alone is a slow machine's, and
#   is only named. Whatever else goes wrong fails the run as ever.
#   --shard takes the targets whose place in the list, from 0, is index
#   modulo count. --since takes the targets of what changed since a commit:
#   a source of a target of its prefix (a module they share among them), a
#   module its source takes in by `#[path]`, whatever its prefix, or its
#   dictionary, or the source of the crate its prefix names
#   (lunarlight-<component>), or, where no crate has that name, of each crate
#   its source names; fuzz/Cargo.toml and fuzz/Cargo.lock reach every
#   target. A run that takes no target says so and passes.
#   --list names the targets the other options choose, one to a line, and
#   runs none.
#
#   fuzz.sh --targets              every target, one to a line
#   fuzz.sh --changed < paths      the targets the changed paths reach
#   fuzz.sh --result <status> <kept> < log   what one run came to
#   fuzz.sh --plan <left> <targets> <seconds> [whole]   the seconds the next
#     of <targets> targets runs for with <left> seconds to the deadline, or 0
#     where it cannot start; `whole` plans it as --whole does
#   fuzz.sh --most <seconds>        the most a run of <seconds> can take
#   fuzz.sh --seeds <seconds>       the most inputs of its corpus a run of
#     <seconds> is given
#
# It reads the repository it is in, or the project FUZZ_ROOT names, as
# lunarlight-check fuzz names the project it checks, whose targets are in
# its own fuzz/.
set -euo pipefail

cd "${FUZZ_ROOT:-$(dirname "$0")/../..}"

toolchain="${FUZZ_TOOLCHAIN:-nightly}"
slowest=30
# The fewest seconds a target is run for, however many share the time: less
# than that is mostly the target starting.
fewest=10
# What a run takes beside its seconds of fuzzing: cargo and the target
# starting, and drawing and reading its corpus. Its last input may run
# `slowest` more before libFuzzer stops it, which is the most a run can take
# past them.
startup=10
# The fewest inputs a second a target is counted to read its corpus at.
# libFuzzer runs every input of the corpus before it fuzzes, and that is not
# held to -max_total_time, so a corpus the nights grew can take longer than
# the whole run: markdown_parse read 8,622 inputs at 157 a second. A run is
# given no more of its corpus than it reads in half its seconds at this
# rate, drawn anew each run, so the other half fuzzes and each input is read
# by some run; what it finds is kept in the corpus as ever.
reads=100

targets() {
  sed -n 's/^name = "\([a-z0-9_]*\)"$/\1/p' fuzz/Cargo.toml
}

# The crates a target answers for, one to a line, by the rule above.
crates() {
  local target="$1" prefix="${1%%_*}"
  if [[ -d "crates/lunarlight-${prefix}" ]]; then
    echo "lunarlight-${prefix}"
  else
    grep -o 'lunarlight_[a-z0-9_]*' "fuzz/fuzz_targets/${target}.rs" | tr _ - | sort -u
  fi
}

# The modules a target takes in from beside it, one to a line: each file
# its source names in a `#[path]` with no directory.
modules() {
  local target="$1"
  sed -n 's/^#\[path = "\([a-z0-9_]*\.rs\)"\]$/\1/p' "fuzz/fuzz_targets/${target}.rs"
}

# The targets the paths on stdin reach.
changed() {
  local paths target prefix crate module
  paths="$(cat)"
  # What every target is built from: its manifest and its lockfile.
  if grep -qxE 'fuzz/Cargo\.(toml|lock)' <<<"$paths"; then
    targets
    return
  fi
  while IFS= read -r target; do
    prefix="${target%%_*}"
    if grep -qxF "fuzz/${prefix}.dict" <<<"$paths" || grep -q "^fuzz/fuzz_targets/${prefix}_" <<<"$paths"; then
      echo "$target"
      continue
    fi
    while IFS= read -r module; do
      if grep -qxF "fuzz/fuzz_targets/${module}" <<<"$paths"; then
        echo "$target"
        continue 2
      fi
    done < <(modules "$target")
    while IFS= read -r crate; do
      if grep -q "^crates/${crate}/src/" <<<"$paths"; then
        echo "$target"
        break
      fi
    done < <(crates "$target")
  done < <(targets)
}

# The seconds each of `count` targets runs for, where they share `within`
# seconds and none runs longer than `seconds`.
# The most a run of `seconds` can take, which its outer limit holds it to.
most() {
  echo $(($1 + startup + slowest))
}

# The most inputs of its corpus a run of `seconds` is given, by `reads`.
seeds() {
  echo $(($1 * reads / 2))
}

# The seconds the next of `count` targets runs for with `left` seconds to
# the deadline: an even share of what is left once the last run's slowest
# input is set aside, less what starting it takes, and no more than lets it
# end by the deadline at the most it can take; no
# longer than `seconds`, and no shorter than `fewest` unless `seconds` is;
# and 0 where a run of that, at the most it can take, would end past the
# deadline. Each target is planned as it starts, so what the ones before it
# took is counted. A `whole` run shares nothing: `seconds`, or 0.
plan() {
  local left="$1" count="$2" seconds="$3" whole="${4:-}" each
  if [[ -n "$whole" ]]; then
    each="$seconds"
  else
    each=$(((left - slowest) / (count > 0 ? count : 1) - startup))
    each=$((each < left - startup - slowest ? each : left - startup - slowest))
    each=$((each < fewest ? fewest : each))
    each=$((each < seconds ? each : seconds))
  fi
  if [[ "$(most "$each")" -gt "$left" ]]; then
    echo 0
  else
    echo "$each"
  fi
}

# Whether `text` is a whole number of seconds, written as bash reads one in
# base ten: no leading 0, which it would read as octal.
whole() {
  local text="$1"
  [[ "$text" =~ ^(0|[1-9][0-9]*)$ ]]
}

# What a run of a target came to, from its exit status, how many inputs it
# kept in fuzz/artifacts, and its log on stdin: the runs libFuzzer says it
# made, a tab, and `held` or why it did not.
result() {
  local status="$1" kept="$2" runs
  runs="$(sed -n 's/^Done \([0-9]*\) runs in .*/\1/p' | tail -1)"
  printf '%s\t' "${runs:-0}"
  if [[ "$status" -ne 0 && "$kept" -gt 0 ]]; then
    echo "found an input, which is in fuzz/artifacts"
  elif [[ "$status" -eq 124 || "$status" -eq 137 ]]; then
    echo "ran past the most it can take, and was stopped"
  elif [[ "$status" -ne 0 ]]; then
    echo "did not start, or ended with ${status} and kept no input"
  elif [[ -z "$runs" || "$runs" -eq 0 ]]; then
    echo "ran no input"
  else
    echo held
  fi
}

case "${1:-}" in
  --result)
    result "$2" "$3"
    exit
    ;;
  --targets)
    targets
    exit
    ;;
  --changed)
    changed
    exit
    ;;
  --plan)
    plan "$2" "$3" "$4" "${5:-}"
    exit
    ;;
  --most)
    most "$2"
    exit
    ;;
  --seeds)
    seeds "$2"
    exit
    ;;
  *) ;;
esac

seconds=60
if whole "${1:-}"; then
  seconds="$1"
  shift
fi
chosen="$(targets)"
within=""
whole=""
finds=""
list=""
while [[ "$#" -gt 0 ]]; do
  case "$1" in
    --shard)
      index="${2%/*}" count="${2#*/}"
      chosen="$(awk -v index_="$index" -v count="$count" 'NR % count == (index_ + 1) % count' <<<"$chosen")"
      shift 2
      ;;
    --since)
      reached="$(git diff --name-only "$2" HEAD -- | changed)"
      chosen="$(grep -xF -f <(printf '%s\n' "$reached") <<<"$chosen" || true)"
      shift 2
      ;;
    --within)
      if ! whole "${2:-}"; then
        echo "fuzz: --within takes a number of seconds" >&2
        exit 2
      fi
      within="$2"
      shift 2
      ;;
    --whole)
      whole=whole
      shift
      ;;
    --finds)
      finds="${2:?fuzz: --finds takes a directory}"
      shift 2
      ;;
    --list)
      list=list
      shift
      ;;
    *)
      echo "fuzz: there is no option $1" >&2
      exit 2
      ;;
  esac
done

if [[ -n "$list" ]]; then
  grep . <<<"$chosen" || true
  exit 0
fi

if [[ -z "$(tr -d '[:space:]' <<<"$chosen")" ]]; then
  echo "fuzz: no target was chosen, so nothing was run"
  exit 0
fi

# cargo-fuzz builds for the target it was itself built for unless it is
# told another, and the release CI installs is built for musl, whose
# statically linked libc the sanitizer cannot run beside. The targets are
# built for the compiler's own host instead.
host="$(rustc "+${toolchain}" -vV | sed -n 's/^host: //p')"

summary=("| target | seconds | runs | result |" "| --- | --- | --- | --- |")
write_summary() {
  if [[ -n "${GITHUB_STEP_SUMMARY:-}" ]]; then
    printf '%s\n' "${summary[@]}" >> "$GITHUB_STEP_SUMMARY"
  fi
}

# Only the targets chosen are built: the first builds what they share, and
# each after it links its own.
echo "fuzz: building the targets chosen"
while IFS= read -r target; do
  if ! cargo "+${toolchain}" fuzz build --fuzz-dir fuzz --target "$host" "$target"; then
    summary+=("| \`${target}\` | 0 | 0 | did not build |")
    write_summary
    echo "fuzz: ${target} did not build, so none was run" >&2
    exit 1
  fi
done <<<"$chosen"

# How many artifacts a target has left: none where its directory is not yet
# made, as on a fresh runner, where `find` fails and pipefail would end the
# run with no word said.
found() {
  local target="$1"
  if [[ -d "fuzz/artifacts/${target}" ]]; then
    find "fuzz/artifacts/${target}" -type f | wc -l
  else
    echo 0
  fi
}

# The inputs a target failed on that are left, one to a line. A slow unit is
# one libFuzzer kept for being slow, and went on from.
inputs() {
  local target="$1"
  if [[ -d "fuzz/artifacts/${target}" ]]; then
    find "fuzz/artifacts/${target}" -type f ! -name 'slow-unit-*' | LC_ALL=C sort
  fi
}

# Keeps the input a target failed on for night_finds.py, once it was run
# again, and says what came of it. It fails, and says nothing, where there is
# no such input or it cannot be kept.
keep() {
  local target="$1" before="$2" input again=0
  input="$(LC_ALL=C comm -13 <(printf '%s\n' "$before") <(inputs "$target") | head -1)"
  if [[ -z "$input" ]]; then
    return 1
  fi
  limited "$fewest" cargo "+${toolchain}" fuzz run --fuzz-dir fuzz --target "$host" "$target" "$input" -- \
    "-timeout=${slowest}" </dev/null >/dev/null 2>&1 || again="$?"
  if [[ "$again" -eq 0 && "$(basename "$input")" == timeout-* ]]; then
    echo "took too long over an input once, and not when it was run again"
    return
  fi
  if [[ "$again" -eq 0 ]]; then again=no; else again=yes; fi
  # Where it is called, a command that fails does not end the script.
  mkdir -p "${finds}/${target}" && cp "$input" "${finds}/${target}/" && cp "$log" "${finds}/${target}/log" \
    && echo "$again" > "${finds}/${target}/again" || return 1
  echo "found an input, which an issue tells of"
}

# Each run under an outer limit of the most it can take, where the system
# has `timeout`; it signals the run's whole process group, the target
# cargo started included.
limited() {
  local each="$1"
  shift
  if command -v timeout >/dev/null; then
    timeout --kill-after=5 "$(most "$each")" "$@"
  else
    "$@"
  fi
}

# Whether a run of `each` seconds is given a sample of its corpus: not
# where the whole of it is no more than `seeds`, as cargo-fuzz then gives
# it fuzz/corpus/<target>. Else libFuzzer is given an empty corpus dir,
# which it writes what it finds to and kept() moves into the corpus, and
# reads the sample from the file -seed_inputs names, a list of the inputs
# split by commas, as an input is named for its own hash and holds none.
sampled() {
  local target="$1" each="$2" corpus most
  corpus="${PWD}/fuzz/corpus/${target}"
  most="$(seeds "$each")"
  if [[ ! -d "$corpus" || "$(find "$corpus" -type f | wc -l)" -le "$most" ]]; then
    return 1
  fi
  rm -rf "${scratch:?}/found" && mkdir "${scratch}/found" || return 2
  # A sample of `most` drawn by awk alone, which reads every name, so no
  # command ends the pipe early under pipefail.
  find "$corpus" -type f | awk -v most="$most" 'BEGIN { srand() }
    NR <= most { kept[NR] = $0; next }
    { at = int(rand() * NR) + 1; if (at <= most) kept[at] = $0 }
    END { for (k = 1; k <= most; k++) printf "%s%s", (k > 1 ? "," : ""), kept[k] }' > "${scratch}/sample" || return 2
  echo "fuzz: ${target} is given ${most} of the inputs of its corpus"
}

# Moves what a run given a sample found into its corpus. An input is named
# for its own hash, so one the corpus holds is the same input.
kept() {
  local target="$1"
  if [[ -d "${scratch}/found" ]]; then
    find "${scratch}/found" -type f -exec mv -f {} "fuzz/corpus/${target}/" \;
    rm -rf "${scratch:?}/found" "${scratch:?}/sample"
  fi
}

log="$(mktemp)"
scratch="$(mktemp -d)"
trap 'rm -rf "$log" "$scratch"' EXIT
failed=()
unreached=()
count="$(grep -c . <<<"$chosen")"
while IFS= read -r target; do
  each="$seconds"
  if [[ -n "$within" ]]; then
    each="$(plan "$((within - SECONDS))" "$count" "$seconds" "$whole")"
  fi
  count=$((count - 1))
  if [[ "$each" -eq 0 ]]; then
    unreached+=("$target")
    summary+=("| \`${target}\` | 0 | 0 | not run: the time ran out |")
    continue
  fi
  options=("-max_total_time=${each}" "-timeout=${slowest}")
  dictionary="fuzz/${target%%_*}.dict"
  if [[ -f "$dictionary" ]]; then
    options+=("-dict=${dictionary}")
  fi
  before="$(found "$target")"
  had="$(inputs "$target")"
  dirs=()
  sample=0
  sampled "$target" "$each" || sample="$?"
  if [[ "$sample" -eq 0 ]]; then
    dirs=("${scratch}/found")
    options+=("-seed_inputs=@${scratch}/sample")
  elif [[ "$sample" -ne 1 ]]; then
    # Its outer limit still holds the run, which reads all of it.
    echo "::warning::fuzz: ${target}'s corpus could not be sampled, so it is given whole"
    rm -rf "${scratch:?}/found" "${scratch:?}/sample"
  fi
  echo "fuzz: ${target} for ${each} s"
  status=0
  limited "$each" cargo "+${toolchain}" fuzz run --fuzz-dir fuzz --target "$host" "$target" ${dirs[@]+"${dirs[@]}"} \
    -- "${options[@]}" 2>&1 | tee "$log" || status="${PIPESTATUS[0]}"
  kept "$target"
  after="$(found "$target")"
  answer="$(result "$status" "$((after - before))" < "$log")"
  runs="${answer%%$'\t'*}" said="${answer#*$'\t'}"
  if [[ -n "$finds" ]] && told="$(keep "$target" "$had")"; then
    summary+=("| \`${target}\` | ${each} | ${runs} | ${told} |")
    echo "::warning::fuzz: ${target} ${told}"
    continue
  fi
  summary+=("| \`${target}\` | ${each} | ${runs} | ${said} |")
  if [[ "$said" != held ]]; then
    echo "::error::fuzz: ${target} ${said}"
    failed+=("$target")
  fi
done <<<"$chosen"
write_summary

if [[ "${#unreached[@]}" -gt 0 ]]; then
  level=warning
  if [[ -n "$whole" ]]; then
    level=error
  fi
  echo "::${level}::fuzz: the time ran out before ${#unreached[@]} target(s): ${unreached[*]}"
fi
if [[ "${#failed[@]}" -gt 0 ]]; then
  echo "fuzz: these targets failed:" >&2
  printf '  %s\n' "${failed[@]}" >&2
  exit 1
fi
if [[ -n "$whole" && "${#unreached[@]}" -gt 0 ]]; then
  exit 1
fi
