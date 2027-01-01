#!/usr/bin/env bash
# Builds the module once per engine, as a Worker that uses one engine would
# carry it, runs that engine's vectors through it, and holds each build to
# its size budget. Then the build of redact and webhook together, which SPEC
# 2.3 gives a budget of its own.
#
# It needs node and pnpm, with the TypeScript packages installed, and what
# build.sh needs to build. `--workerd` runs the
# vectors inside workerd too, through Miniflare, as
# .github/scripts/miniflare.sh provides it.
#
# usage: vectors.sh [--workerd]
set -euo pipefail

cd "$(dirname "$0")/../.."

# In bytes, gzipped. A budget is raised on purpose, in the change that needs
# it. Those of redact, session, token, webauthn and redact with webhook are
# the size of the build and about 1% more, and the others leave more room.
# Every module carries lunarlight-withheld, which takes a credential out of
# an error's words, and writes what an error says more as JSON; session and
# token hand a credential they made beside their JSON. Most of redact
# is the regex compiler its callers' patterns need, and Aho-Corasick.
# openid holds the rules of an ID token and their claim patterns, and the
# ECDSA on P-256 and P-384, the RSA and the Ed25519 a token may be signed
# with; webhook-id-token is openid beside webhook; webhook-sign the signer and the reader of a private key. webauthn
# holds ECDSA, RSA, Ed25519 and the SHA-1 of TPM attestations; auth is what a
# sign-in service carries: webauthn, token, session, webhook-id-token and
# webhook-sign, so webhook whole.
# webhook-id-token with webhook-sign is webhook whole, which the web package
# carries (bundle.sh).
budget() {
  case "$1" in
    openid) echo 245000 ;;
    redact) echo 352700 ;;
    webhook) echo 239500 ;;
    webhook-id-token) echo 295000 ;;
    webhook-sign) echo 290000 ;;
    statement) echo 165000 ;;
    session) echo 101100 ;;
    token) echo 223900 ;;
    webauthn) echo 290400 ;;
    auth) echo 500000 ;;
    webhook-id-token,webhook-sign) echo 332500 ;;
    # SPEC 2.3: what a Worker that redacts and verifies carries.
    redact,webhook) echo 470300 ;;
    *) return 1 ;;
  esac
}

workerd=()
if [[ "${1:-}" == "--workerd" ]]; then
  workerd=(--workerd "$(.github/scripts/miniflare.sh)")
fi

# The package of every other engine is loaded from its source, to see that
# it refuses a build without its engine, and the packages it depends on from
# what they build to; so they are built first.
pnpm --dir packages/ts --recursive run build > /dev/null

failed=0
for features in openid redact webhook webhook-id-token webhook-sign statement session token webauthn auth webhook-id-token,webhook-sign redact,webhook; do
  built="$(bindings/wasm/build.sh "$features")"
  size="$(gzip -9 -c "${built}/engines_bg.wasm" | wc -c | tr -d ' ')"
  most="$(budget "$features")"
  echo "wasm ${features}: ${size} bytes gzipped, of ${most}"
  if [[ "$size" -gt "$most" ]]; then
    failed=1
  fi
  # A part of an engine that answers vectors of its own, as webhook-id-token
  # does, is run through with every vector of its engine, which the build
  # without it passes over the part's cases of. openid is run through with
  # its own vectors, as an engine is. Signing, webhook-sign, is run
  # through by its package's own vectors script, which signs every signed
  # vector again through it. session, token and webauthn are run through by
  # their packages' tests of the module, which read the build from where
  # build.sh wrote it; auth is the four of them together, and each package
  # bundle.sh builds is checked whole by packages/ts/tools/bundled.ts.
  case "$features" in
    *,* | webhook-sign | auth) ;;
    session | token | webauthn)
      (cd packages/ts && pnpm exec vitest run --root . --config vitest.wasm.config.js "${features}/") || failed=1 ;;
    *) node packages/ts/tools/wasm.ts "${features%%-*}" "$built" ${workerd[@]+"${workerd[@]}"} || failed=1 ;;
  esac
done
exit "$failed"
