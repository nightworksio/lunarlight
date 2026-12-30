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
#   vectors-waived.sh <file of crates> <base commit>
#
# What fails it is what keeps the proof from being made: a crate with no
# vectors runner, and a run of cargo-mutants that ends other than with every
# mutant caught (0), some missed (2) or some timed out (3), such as one
# whose vectors fail unmutated. It runs in place, under the workspace's
# .cargo/mutants.toml and nextest's `mutants` profile, as mutants.sh does,
# each test under a bound of memory (bounded.sh).
set -euo pipefail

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
while IFS= read -r crate; do
  [[ -n "$crate" ]] || continue
  if [[ ! "$crate" =~ ^lunarlight-[a-z0-9-]+$ || ! -f "crates/${crate}/tests/vectors.rs" ]]; then
    echo "::error::vectors-waived: ${crate} has no vectors runner, crates/${crate}/tests/vectors.rs, to test its waiver against"
    failed=1
    continue
  fi
  diff="${scratch}/${crate}.diff"
  git diff --no-ext-diff --no-color --end-of-options "$base" -- "crates/${crate}/src" >"$diff"
  out="${scratch}/${crate}"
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
exit "$failed"
