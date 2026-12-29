#!/usr/bin/env bash
# Stryker over the project in the current directory, with the arguments
# given, where a mutant whose tests time out is not yet caught.
#
# Stryker counts a timeout as a catch, and on a busy runner a mutant no test
# kills can run out of time like one that loops without end. So each mutant
# that timed out runs again, in a second run of their places alone
# (kit-timeouts.py ranges): one at a time, and with a longer limit, so
# nothing else takes its time. That run's report is the answer
# (kit-timeouts.py verdict): a mutant that survives it fails this script,
# and one that times out again is named in the job's summary and counted as
# caught. Each way this fails writes an `::error::` line naming its cause,
# so an issue opened from the run says more than its exit code. Only the timed-out mutants and those of the same code run twice,
# after a first run of the tests related to their files.
#
# The project's Stryker configuration lists the `json` reporter, which
# writes REPORT, reports/mutation/mutation.json where it is unset. Where a
# run that passed leaves no report, it tested no mutant or its configuration
# lists no such reporter: this says so and passes, and a timeout is then
# what Stryker counts it as.
#
# RERUN_TIMEOUT_MS and RERUN_TIMEOUT_FACTOR are the second run's
# --timeoutMS and --timeoutFactor, 20000 and 3 where they are unset: four
# times and twice what Stryker allows a mutant by default, with the runner
# to itself.
#
#   kit-stryker.sh [<argument of `stryker run`>...]
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
report="${REPORT:-reports/mutation/mutation.json}"
first="${report%.json}.first.json"

# A report an earlier run left is not this run's answer.
rm -f "$report" "$first"

status=0
pnpm exec stryker run "$@" || status=$?
if [[ ! -f "$report" ]]; then
  if [[ "$status" -eq 0 ]]; then
    echo "kit-stryker: the run left no ${report}: it tested no mutant, or the configuration lists no json reporter, so no timeout is run again"
  fi
  exit "$status"
fi
mv "$report" "$first"

again="$(python3 "${here}/kit-timeouts.py" ranges "$first")"
if [[ -z "$again" ]]; then
  exit "$status"
fi
echo "kit-stryker: mutants timed out, which run again alone: ${again}"

alone=0
pnpm exec stryker run --mutate "$again" --concurrency 1 \
  --timeoutMS "${RERUN_TIMEOUT_MS:-20000}" --timeoutFactor "${RERUN_TIMEOUT_FACTOR:-3}" || alone=$?
if [[ ! -f "$report" ]]; then
  echo "::error::kit-stryker: the run of the timed-out mutants alone left no ${report}, so nothing says they are caught"
  exit 1
fi

caught=0
python3 "${here}/kit-timeouts.py" verdict "$first" "$report" | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}" || caught=$?
if [[ "$caught" -ne 0 ]]; then
  echo "::error::kit-stryker: a mutant that timed out is not caught when it runs alone"
elif [[ "$alone" -ne 0 ]]; then
  echo "::error::kit-stryker: Stryker failed the run of the timed-out mutants alone, though its report holds none that is not caught"
elif [[ "$status" -ne 0 ]]; then
  echo "::error::kit-stryker: Stryker failed the first run, though the mutants that timed out in it are caught when they run alone: a mutant survived it, or its score is under the break threshold"
fi
if [[ "$status" -ne 0 || "$alone" -ne 0 || "$caught" -ne 0 ]]; then
  exit 1
fi
