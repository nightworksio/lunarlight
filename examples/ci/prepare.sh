#!/usr/bin/env bash
# Makes the project in the directory it is run from, examples/ci/rust, php or
# ts, the one kit.yml holds a tier of the kit to: as it is, or as one of its
# twins, each of which breaks one tier. kit.yml runs it as the kit's
# `before`, in every job of a tier.
#
#   ../prepare.sh          the project as it is
#   ../prepare.sh <twin>   the project with twins/<language>/<twin>/ laid
#                          over it, or, for `secret`, with a private key in it
#
# Then it makes the project a repository of its own, of one commit, so
# gitleaks reads its history alone, and typos and the tools read its own
# .gitignore, as they would in the project it stands for.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
language="$(basename "$PWD")"
twin="${1:-}"

case "$twin" in
  "") ;;
  secret)
    # A key made here and now, so none is written in the repository: gitleaks
    # knows it by its armour.
    openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -out deploy.pem 2>/dev/null
    ;;
  *)
    if [[ ! -d "${here}/twins/${language}/${twin}" ]]; then
      echo "prepare: ${language} has no twin ${twin}" >&2
      exit 2
    fi
    cp -R "${here}/twins/${language}/${twin}/." .
    ;;
esac

git init --quiet
git add --all
git -c user.name=kit -c user.email=kit@example.invalid -c commit.gpgsign=false \
  commit --quiet --message "the fixture${twin:+ as its twin ${twin}}"
