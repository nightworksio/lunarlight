#!/usr/bin/env bash
# Gives the project in the directory it is run from, made a repository of
# its own by prepare.sh, a history the release train is held to in kit.yml:
#
#   ../train.sh first     a feature and no release before it, so 0.1.0
#   ../train.sh patch     a fix since v0.1.0, so 0.1.1
#   ../train.sh minor     a breaking change since v0.1.0, so 0.2.0
#   ../train.sh nothing   a test alone since v0.1.0, so nothing to release
#
# A tag of another name, as `check-v0.9.0` is, stands on the newest commit
# in each, and the train must not read it as a release.
set -euo pipefail

case="${1:?usage: train.sh <first|patch|minor|nothing>}"

commit() {
  echo "$1" >> history.txt
  git add history.txt
  git -c user.name=kit -c user.email=kit@example.invalid -c commit.gpgsign=false \
    commit --quiet --message "$1"
}

case "$case" in
  first) ;;
  patch | minor | nothing) git tag v0.1.0 ;;
  *)
    echo "train: there is no history ${case}" >&2
    exit 2
    ;;
esac
case "$case" in
  first) commit "feat(add): a sum of any two numbers" ;;
  patch) commit "fix(add): a sum below zero keeps its sign" ;;
  minor) commit "feat(add)!: a sum takes a list" ;;
  nothing) commit "test(add): one more case" ;;
esac
git tag check-v0.9.0
