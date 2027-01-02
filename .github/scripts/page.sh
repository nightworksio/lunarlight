#!/usr/bin/env bash
# Builds the example page of lunarlight-dom for wasm32-unknown-unknown into
# target/page, with what its tests call of the page's client and of Leptos
# beside it, serves it on this machine alone, and has it tried by the
# keyboard in the Chrome that is installed
# (crates/lunarlight-shots/tests/page.rs). A person tries the same page with a
# screen reader (.docs/guides/try-a-page.md). Beside it are pages whose texts
# are shot in Chrome and in Firefox (crates/lunarlight-shots/tests/texts.rs).
#
# It needs python3, which serves the page, the wasm32-unknown-unknown target,
# and a wasm-bindgen of the version in Cargo.lock, which wasm-bindgen.sh
# checks. With no Chrome or no Firefox on the PATH the tests fail in CI and say
# that they were skipped elsewhere; LUNARLIGHT_CHROME and LUNARLIGHT_FIREFOX
# name one that is not on it.
#
# usage: page.sh [--install]
#   --install   install the wasm-bindgen of the right version where it is not
#               the one on the PATH, rather than fail and say so
set -euo pipefail

cd "$(dirname "$0")/../.."

.github/scripts/wasm-bindgen.sh "$@"

# No test runs the examples and the host's build leaves them empty, so they
# are built here, and refused on a warning.
echo "page: the example page of lunarlight-dom, and what is called beside it"
RUSTFLAGS="-D warnings" cargo build --locked --target wasm32-unknown-unknown \
  -p lunarlight-dom -p lunarlight-egress-fetch -p lunarlight-leptos \
  --example page --example asked_page --example joined_page
mkdir -p target/page
for built in page asked_page joined_page; do
  wasm-bindgen --target web --out-dir target/page/built --out-name "$built" \
    "target/wasm32-unknown-unknown/debug/examples/${built}.wasm"
done
cp crates/lunarlight-dom/examples/page.html target/page/index.html

# The tests are built before the page is served, so that nothing is left to
# wait for but the page.
cargo test --locked -p lunarlight-shots --test page --test texts --no-run

# The server takes a port of the system's choosing and says which in its
# first line, which is waited for through a pipe beside the page.
pipe=target/page-said
[[ -p "$pipe" ]] || mkfifo "$pipe"
python3 -u -m http.server --bind 127.0.0.1 --directory target/page 0 \
  >"$pipe" 2>target/page-requests &
server=$!
trap 'kill "$server" 2>/dev/null || true' EXIT
if ! read -r -t 30 said <"$pipe" || [[ ! "$said" =~ port\ ([0-9]+) ]]; then
  echo "page: the server did not say where it listens: ${said:-nothing}" >&2
  cat target/page-requests >&2
  exit 1
fi

# Two browsers at a time, so that none waits long for a runner's few cores.
LUNARLIGHT_PAGE="http://127.0.0.1:${BASH_REMATCH[1]}/" LUNARLIGHT_PAGE_FILES="$PWD/target/page" \
  cargo test --locked --no-fail-fast -p lunarlight-shots --test page --test texts -- --ignored --test-threads=2
