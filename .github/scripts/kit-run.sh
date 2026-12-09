#!/usr/bin/env bash
# The commands of one tier of the kit, each run whatever the one before it
# said, so one failure hides none of the others. COMMANDS holds them, one to
# a line; a blank line, or one whose first character past its indentation is
# `#`, is a comment and runs nothing. Each line runs alone in `bash -c` with
# `-euo pipefail`, in the directory this script is started in, so a `cd` or
# a variable set on one line is gone on the next.
#
# VARIABLES holds `NAME=value` lines, each set in every command's
# environment as it is written: nothing in a value is expanded or run, so a
# value handed on from another job's output cannot become a command. MINUTES,
# where it is set, ends each command after that many minutes, and TITLE
# names the tier in what is written.
#
# Each command's output is a group of the log, and a table of the commands
# and how each ended is appended to the step's summary, where the CI names
# one. It exits 1 when a command failed, and when there was none to run: a
# tier that is asked for and runs nothing has proved nothing. It exits 2
# when a variable is not `NAME=value`.
set -uo pipefail

title="${TITLE:-kit}"

# A text written in a workflow command's message, where `%` and a line
# break would be read as an escape or end it.
escaped() {
  local text="${1//'%'/%25}"
  text="${text//$'\r'/%0D}"
  echo "${text//$'\n'/%0A}"
}

while IFS= read -r line; do
  [[ -n "${line//[[:space:]]/}" && "${line#"${line%%[![:space:]]*}"}" != \#* ]] || continue
  name="${line%%=*}"
  if [[ "$line" != *=* || ! "$name" =~ ^[A-Za-z_][A-Za-z0-9_]*$ ]]; then
    echo "::error::$(escaped "${title}: the variable '${line}' is not NAME=value")"
    exit 2
  fi
  export "${name}=${line#*=}"
done <<<"${VARIABLES:-}"

limit=()
if [[ -n "${MINUTES:-}" ]]; then
  limit=(timeout --kill-after=60 "${MINUTES}m")
fi

ran=0
failed=0
rows=()
while IFS= read -r line; do
  command="${line#"${line%%[![:space:]]*}"}"
  [[ -n "$command" && "$command" != \#* ]] || continue
  ran=$((ran + 1))
  echo "::group::$(escaped "$command")"
  if ${limit[@]+"${limit[@]}"} bash -euo pipefail -c "$command"; then
    outcome=passed
  else
    outcome=failed
    failed=$((failed + 1))
  fi
  echo "::endgroup::"
  if [[ "$outcome" == failed ]]; then
    echo "::error::$(escaped "${title}: ${command} failed")"
  fi
  rows+=("| <code>$(sed 's/&/\&amp;/g; s/</\&lt;/g; s/>/\&gt;/g; s/|/\&#124;/g' <<<"$command")</code> | ${outcome} |")
done <<<"${COMMANDS:-}"

if [[ "$ran" -eq 0 ]]; then
  echo "::error::$(escaped "${title}: the tier names no command, so it has proved nothing")"
  exit 1
fi
if [[ -n "${GITHUB_STEP_SUMMARY:-}" ]]; then
  {
    echo "### ${title}"
    echo
    echo "| command | outcome |"
    echo "| --- | --- |"
    printf '%s\n' "${rows[@]}"
    echo
  } >> "$GITHUB_STEP_SUMMARY"
fi
echo "${title}: ${failed} of ${ran} commands failed"
[[ "$failed" -eq 0 ]]
