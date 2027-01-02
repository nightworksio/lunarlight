#!/usr/bin/env bash
# The proof a waiver of the vectors rule lacks. vectors-touched.sh passes a
# crate whose source changed without its vectors where a commit says the
# change leaves every answer as it was, and writes the crates it passed so
# to a file. A waiver is its author's word: this tests each such crate's
# mutants of the change since <base> against its vectors runner alone
# (tests/vectors.rs), and names each that survives. A survivor is a line of
# the change no vector reads, which a waiver can be right or wrong about,
# so it is reported, in the log and the step's summary, and fails nothing.
#
# It runs in the vectors tier, one crate after another, so it takes some
# WAIVED_MOST mutants, 60 by default, about twenty minutes of them, each
# crate's unmutated build counted as three. A crate whose mutants are past
# that is named as not asked, in the log and the summary: the mutants tier
# tests every one of them against the crate's whole suite all the same.
#
#   vectors-waived.sh <file of crates> <base commit>
#
# A crate with neither a vector nor a vectors runner has nothing to test a
# waiver against, as one whose answers are a page's has: no vector could have
# read the change, so the waiver covers nothing, and it is passed over with a
# notice. vectors-touched.sh asks the same crate for a vector, or a waiver,
# all the same.
#
# What fails it is what keeps the proof from being made: a crate that is not
# there, one with vectors and no runner of them, and a run of cargo-mutants that ends other than with every
# mutant caught (0), some missed (2) or some timed out (3), such as one
# whose vectors fail unmutated. It runs in place, under the workspace's
# .cargo/mutants.toml and nextest's `mutants` profile, as mutants.sh does,
# each test under a bound of memory (bounded.sh).
set -euo pipefail

most="${WAIVED_MOST:-60}"
listed="${1:?usage: vectors-waived.sh <file of crates> <base commit>}"
base="${2:?usage: vectors-waived.sh <file of crates> <base commit>}"
here="$(cd "$(dirname "$0")" && pwd)"
cd "${here}/../.."

if [[ ! -s "$listed" ]]; then
  echo "vectors-waived: no crate passed the vectors rule by a waiver alone"
  exit 0
fi

export NEXTEST_PROFILE=mutants
# What every crate's run is asked beside its package, its diff and its
# output, which flags.py asks cargo-mutants to take: the vectors runner is
# the only test target built and run.
flags=(--in-place --no-shuffle --cargo-test-arg=--test=vectors)
scratch="$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/vectors-waived.XXXXXX")"
summary="${GITHUB_STEP_SUMMARY:-/dev/null}"
failed=0
taken=0
left=()
while IFS= read -r crate; do
  [[ -n "$crate" ]] || continue
  if [[ ! "$crate" =~ ^lunarlight-[a-z0-9-]+$ || ! -d "crates/${crate}" ]]; then
    echo "::error::vectors-waived: there is no crate ${crate}, whose waiver is to be tested"
    failed=1
    continue
  fi
  if [[ ! -f "crates/${crate}/tests/vectors.rs" ]]; then
    vectors="vectors/${crate#lunarlight-}"
    if [[ -d "$vectors" && -n "$(find "$vectors" -type f -name '*.json' -print -quit)" ]]; then
      echo "::error::vectors-waived: ${crate} has vectors, ${vectors}/, and no runner of them, crates/${crate}/tests/vectors.rs, to test its waiver against"
      failed=1
      continue
    fi
    echo "::notice::vectors-waived: ${crate} has no vectors, so its waiver covers nothing and there is nothing to test it against"
    continue
  fi
  diff="${scratch}/${crate}.diff"
  git diff --no-ext-diff --no-color --end-of-options "$base" -- "crates/${crate}/src" >"$diff"
  out="${scratch}/${crate}"
  if ! names="$(cargo mutants --list --package "$crate" --in-diff "$diff" "${flags[@]}")"; then
    echo "::error::vectors-waived: cargo-mutants does not list the mutants of ${crate}, so its waiver is not tested"
    failed=1
    continue
  fi
  count="$(grep -c . <<<"$names" || true)"
  if [[ "$count" -gt 0 && $((taken + count + 3)) -gt "$most" ]]; then
    echo "::warning::vectors-waived: ${crate}'s waiver is not asked: its change has ${count} mutants, past what is left of the ${most} the tier takes"
    left+=("${crate} (${count} mutants)")
    continue
  fi
  [[ "$count" -eq 0 ]] || taken="$((taken + count + 3))"
  code=0
  "${here}/bounded.sh" cargo mutants --package "$crate" --in-diff "$diff" --output "$out" "${flags[@]}" || code=$?
  case "$code" in
    0 | 2 | 3) ;;
    *)
      echo "::error::vectors-waived: cargo-mutants ended with ${code} over ${crate}'s vectors, so its waiver is not tested"
      failed=1
      continue
      ;;
  esac
  survivors="$(cat "${out}/mutants.out/missed.txt" "${out}/mutants.out/timeout.txt" 2>/dev/null || true)"
  if [[ -z "$survivors" ]]; then
    echo "vectors-waived: every mutant of ${crate}'s change is caught by its vectors"
    continue
  fi
  count="$(grep -c . <<<"$survivors")"
  echo "::warning::vectors-waived: ${count} mutants of ${crate}'s waived change survive its vectors, so no vector reads those lines"
  {
    echo "### Waived and unread by a vector: ${crate}"
    echo
    echo "A commit says this change leaves every answer as it was. These mutants of it survive the vectors:"
    echo
    while IFS= read -r name; do
      echo "- \`${name}\`"
    done <<<"$survivors"
    echo
  } >>"$summary"
  while IFS= read -r name; do
    echo "vectors-waived: survives: ${name}"
  done <<<"$survivors"
done <"$listed"
if [[ "${#left[@]}" -gt 0 ]]; then
  {
    echo "### Waived and not asked"
    echo
    echo "A commit says these changes leave every answer as it was, and they are more mutants than the tier takes:"
    echo
    printf -- '- %s\n' "${left[@]}"
    echo
  } >>"$summary"
fi
exit "$failed"
