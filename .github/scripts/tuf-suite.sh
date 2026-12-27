#!/usr/bin/env bash
# Runs the conformance suite of TUF clients, the project's own, over
# lunarlight-tuf: every case, with none that is expected to fail. The suite
# starts a client on the command line, which is the example `tuf_client` of
# lunarlight-egress-reqwest, serves it repositories from this machine, and
# reads what it trusts and what it fetched.
#
# The suite is fetched at one commit, that of its version 2.5.0, and its
# archive held to a hash. It is run here and is part of no crate. It is
# under the MIT licence: https://github.com/theupdateframework/tuf-conformance
#
# What it is written with, pytest and a TUF library, is installed by pip
# from .github/tuf-suite.txt, each pinned by its version and its hashes,
# into the Python on the PATH. The suite needs faketime there too.
#
# usage: tuf-suite.sh [<argument of pytest>...]
set -euo pipefail

cd "$(dirname "$0")/../.."

commit=1bc18916ee35f753b6eb8ee19dabb98449ca7326
sha256=8e4ee03539b5867be4012526f7d20ca40ee3489a706d7afec602db2e639c0e6b

command -v faketime >/dev/null || {
  echo "tuf-suite: faketime is not on the PATH, and the suite sets the client's clock with it" >&2
  exit 2
}

python -m pip install --disable-pip-version-check --require-hashes --only-binary :all: \
  --requirement .github/tuf-suite.txt

suite="$(mktemp -d)"
trap 'rm -rf "$suite"' EXIT
curl -sSfL --proto '=https' --tlsv1.2 --retry 3 --retry-delay 2 --retry-all-errors \
  -o "${suite}/suite.tar.gz" "https://codeload.github.com/theupdateframework/tuf-conformance/tar.gz/${commit}"
shasum -a 256 --check --strict <<<"${sha256}  ${suite}/suite.tar.gz"
tar -xzf "${suite}/suite.tar.gz" -C "$suite" --strip-components 1

cargo build --locked -p lunarlight-egress-reqwest --example tuf_client
client="$(cargo metadata --locked --no-deps --format-version 1 | jq -r .target_directory)/debug/examples/tuf_client"

# From an empty directory, so that nothing here is read as the suite's.
mkdir "${suite}/run"
cd "${suite}/run"
PYTHONPATH="$suite" PYTHONDONTWRITEBYTECODE=1 \
  python -m pytest -p no:cacheprovider --rootdir "${suite}/tuf_conformance" "${suite}/tuf_conformance" \
  --entrypoint "$client" "$@"
