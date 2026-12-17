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
# It needs the nightly toolchain, which the sanitizer's flags ask for, and
# cargo-fuzz.
#
# usage: fuzz.sh [<seconds>] [--shard <index>/<count>] [--since <commit>] [--within <seconds>]
#   --within shares the seconds given among the targets taken, so a change
#   that reaches most of them ends inside its job's time: each runs for its
#   share, no longer than <seconds> and no shorter than `fewest`.
#   --shard takes the targets whose place in the list, from 0, is index
#   modulo count. --since takes the targets of what changed since a commit:
#   a source of a target of its prefix (a module they share among them) or
#   its dictionary, or the source of the crate its prefix names
#   (lunarlight-<component>), or, where no crate has that name, of each crate
#   its source names. A run that takes no target says so and passes.
#
#   fuzz.sh --targets              every target, one to a line
#   fuzz.sh --changed < paths      the targets the changed paths reach
#   fuzz.sh --result <status> <kept> < log   what one run came to
#   fuzz.sh --share <seconds> <within> <count>   each target's seconds
#
# It reads the repository it is in, or the project FUZZ_ROOT names, as
# lunarlight-check fuzz names the project it checks, whose targets are in
# its own fuzz/.
set -euo pipefail

cd "${FUZZ_ROOT:-$(dirname "$0")/../..}"

slowest=30
# The fewest seconds a target is run for, however many share the time: less
# than that is mostly the target starting.
fewest=10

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

# The targets the paths on stdin reach.
changed() {
  local paths target prefix crate
  paths="$(cat)"
  while IFS= read -r target; do
    prefix="${target%%_*}"
    if grep -qxF "fuzz/${prefix}.dict" <<<"$paths" || grep -q "^fuzz/fuzz_targets/${prefix}_" <<<"$paths"; then
      echo "$target"
      continue
    fi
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
share() {
  local seconds="$1" within="$2" count="$3" each
  each=$((within / (count > 0 ? count : 1)))
  each=$((each < fewest ? fewest : each))
  echo $((each < seconds ? each : seconds))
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
  --share)
    share "$2" "$3" "$4"
    exit
    ;;
  *) ;;
esac

seconds=60
if [[ "${1:-}" =~ ^[0-9]+$ ]]; then
  seconds="$1"
  shift
fi
chosen="$(targets)"
within=""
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
      if [[ ! "${2:-}" =~ ^[0-9]+$ ]]; then
        echo "fuzz: --within takes a number of seconds" >&2
        exit 2
      fi
      within="$2"
      shift 2
      ;;
    *)
      echo "fuzz: there is no option $1" >&2
      exit 2
      ;;
  esac
done

if [[ -z "$(tr -d '[:space:]' <<<"$chosen")" ]]; then
  echo "fuzz: no target was chosen, so nothing was run"
  exit 0
fi

if [[ -n "$within" ]]; then
  seconds="$(share "$seconds" "$within" "$(grep -c . <<<"$chosen")")"
fi

# cargo-fuzz builds for the target it was itself built for unless it is
# told another, and the release CI installs is built for musl, whose
# statically linked libc the sanitizer cannot run beside. The targets are
# built for the compiler's own host instead.
host="$(rustc +nightly -vV | sed -n 's/^host: //p')"

summary=("| target | seconds | runs | result |" "| --- | --- | --- | --- |")
write_summary() {
  if [[ -n "${GITHUB_STEP_SUMMARY:-}" ]]; then
    printf '%s\n' "${summary[@]}" >> "$GITHUB_STEP_SUMMARY"
  fi
}

echo "fuzz: building every target"
if ! cargo +nightly fuzz build --fuzz-dir fuzz --target "$host"; then
  summary+=("| every chosen target | 0 | 0 | did not build |")
  write_summary
  echo "fuzz: the targets did not build, so none was run" >&2
  exit 1
fi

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

log="$(mktemp)"
trap 'rm -f "$log"' EXIT
failed=()
while IFS= read -r target; do
  options=("-max_total_time=${seconds}" "-timeout=${slowest}")
  dictionary="fuzz/${target%%_*}.dict"
  if [[ -f "$dictionary" ]]; then
    options+=("-dict=${dictionary}")
  fi
  before="$(found "$target")"
  echo "fuzz: ${target} for ${seconds} s"
  status=0
  cargo +nightly fuzz run --fuzz-dir fuzz --target "$host" "$target" -- "${options[@]}" 2>&1 | tee "$log" || status="${PIPESTATUS[0]}"
  after="$(found "$target")"
  answer="$(result "$status" "$((after - before))" < "$log")"
  runs="${answer%%$'\t'*}" said="${answer#*$'\t'}"
  summary+=("| \`${target}\` | ${seconds} | ${runs} | ${said} |")
  if [[ "$said" != held ]]; then
    echo "::error::fuzz: ${target} ${said}"
    failed+=("$target")
  fi
done <<<"$chosen"
write_summary

if [[ "${#failed[@]}" -gt 0 ]]; then
  echo "fuzz: these targets failed:" >&2
  printf '  %s\n' "${failed[@]}" >&2
  exit 1
fi
