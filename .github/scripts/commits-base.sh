#!/usr/bin/env bash
# The base of ci.yml's `commits` job: the one it is given, or nothing, which
# skips the job, where the range after it is passed over.
#
#   commits-base.sh <base>
#
# PASSED_OVER is the commit main stands at before one range of more commits
# than the job can build in the time a runner gives it, some of which do not
# build; every other job checks its head whole. The owner decided that for this
# range alone. This script goes, with its call in ci.yml, once the range is on
# main. Should main move before, the range starts at main's new head, and
# PASSED_OVER names that one.
#
# The base alone does not tell the range, as a later push whose range holds it
# can be given the same one. So main itself must stand there too: on a push to
# main, EVENT `push`, as the commit pushed over, BEFORE, and on any other run,
# which a pull request's and a preflight branch's are, as origin/main. Once the
# range is on main neither holds, and every commit is checked.
#
# It says in the run's summary what it passed over. The job is skipped, and not
# one that passed, and the next push's base is this push all the same
# (green-base.sh, SKIPPED).
set -euo pipefail

PASSED_OVER=3a4e75ec4591042bea97911ae6e676106ceedb0a

base="${1-}"
if [[ "${EVENT:?}" == push ]]; then
  main="${BEFORE:-}"
else
  main="$(git rev-parse --verify --quiet refs/remotes/origin/main || true)"
fi
if [[ "$base" != "$PASSED_OVER" || "$main" != "$PASSED_OVER" ]]; then
  echo "$base"
  exit 0
fi
count="$(git rev-list --count --no-merges "${base}..HEAD")"
said="The job \`commits\` checked nothing: the ${count} commits after ${base} are passed over by an exception for this range alone. They are more than the job can build in its time, and some do not build. Every other job checks the head whole."
echo "::warning title=commits passed over::${said}" >&2
if [[ -n "${GITHUB_STEP_SUMMARY:-}" ]]; then
  printf '### Commits passed over\n\n%s\n' "$said" >> "$GITHUB_STEP_SUMMARY"
fi
