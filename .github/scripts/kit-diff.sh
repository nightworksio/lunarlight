#!/usr/bin/env bash
# What changed since the commit a tier holds a change against, in the forms
# the mutation tools take it. EVENT and BASE are what kit-base.sh gave: a
# pull request's change starts where it parts from its base, and a push's at
# BASE, where BASE is a commit of this history; any other run, a push whose
# BASE is not in the history among them, takes everything. BASE is handed
# to git after --end-of-options, so a word that starts with `-` is read as
# the commit it is not, and never as an option.
#
#   kit-diff.sh from               the commit the change starts at, or nothing
#   kit-diff.sh in-diff            `--in-diff <file>` for cargo-mutants, the
#                                  file the diff of the change below this
#                                  directory, its paths written from here,
#                                  or nothing
#   kit-diff.sh ranges <regex>     `<file>:<first>-<last>,...` for Stryker's
#                                  --mutate: the lines the change adds to
#                                  each file below this directory whose path
#                                  from it matches <regex>; `none` where the
#                                  change adds no such line, and nothing
#                                  where everything is taken
#   kit-diff.sh --ranges <strip> <regex> < diff
#                                  the same from a `git diff -U0` on stdin, its
#                                  paths matched and written without <strip>
set -euo pipefail

from() {
  case "${EVENT:-}" in
    pull_request) git merge-base --end-of-options "${BASE:?BASE is the commit the pull request is made against}" HEAD ;;
    push)
      if [[ -n "${BASE:-}" ]] && git cat-file -e --end-of-options "${BASE}^{commit}" 2>/dev/null; then
        echo "$BASE"
      else
        echo "kit-diff: ${BASE:-no base} is not a commit of this history, so everything is taken" >&2
      fi
      ;;
    *) ;;
  esac
}

# The lines a `git diff -U0` on stdin adds to each file whose path, less the
# prefix $1, matches the extended regular expression $2.
ranges() {
  # The two are read from the environment: awk would read escapes in a `-v`.
  STRIP="$1" KEEP="$2" awk '
    /^\+\+\+ / {
      file = substr($2, 3)
      strip = ENVIRON["STRIP"]
      if (strip == "" || index(file, strip) == 1) file = substr(file, length(strip) + 1); else file = ""
      keep = (file != "" && file ~ ENVIRON["KEEP"])
      next
    }
    /^@@ / && keep {
      split($3, added, ",")
      first = substr(added[1], 2)
      count = (2 in added) ? added[2] : 1
      if (count > 0) {
        printf "%s%s:%d-%d", (n++ ? "," : ""), file, first, first + count - 1
      }
    }
  '
}

case "${1:-}" in
  from) from ;;
  in-diff)
    start="$(from)"
    if [[ -n "$start" ]]; then
      # cargo-mutants names a file from the workspace it mutates, so a
      # project in a directory of the repository is handed the diff as its
      # directory sees it; a path from the top would match none of its
      # files, and the change would take no mutant.
      git diff --relative --end-of-options "$start" HEAD > "${RUNNER_TEMP:?}/kit-change.diff"
      echo "--in-diff ${RUNNER_TEMP}/kit-change.diff"
    fi
    ;;
  ranges)
    start="$(from)"
    if [[ -n "$start" ]]; then
      prefix="$(git rev-parse --show-prefix)"
      found="$(git diff -U0 --end-of-options "$start" HEAD -- . | ranges "$prefix" "${2:?name the files to take}")"
      echo "${found:-none}"
    fi
    ;;
  --ranges) ranges "${2?name the prefix}" "${3:?name the files to take}" ;;
  *)
    echo "usage: kit-diff.sh from|in-diff|ranges <regex>|--ranges <strip> <regex>" >&2
    exit 2
    ;;
esac
