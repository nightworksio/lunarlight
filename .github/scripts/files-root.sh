#!/usr/bin/env bash
# The tests of lunarlight-files-std that only root can prove: that a file is
# given to the owner of its directory, and to whom an archive says, by the
# system itself and not by a call a test answers. They are ignored in the
# suite, which nobody runs as root.
#
# The tests are built as whoever runs this, and only their binary is run as
# root, so nothing root wrote is left in the target directory. A hosted runner
# lets its user do so; elsewhere sudo asks. The names are held to the count
# below, as a filter that found none would pass.
#
# usage: files-root.sh
set -euo pipefail

cd "$(dirname "$0")/../.."

host="$(rustc -vV | sed -n 's/^host: //p')"
runner="CARGO_TARGET_$(tr 'a-z-' 'A-Z_' <<<"$host")_RUNNER"
said="$(env "$runner=sudo" cargo test --locked --all-features -p lunarlight-files-std --lib -- --ignored root_gives | tee /dev/stderr)"
grep -q '^test result: ok\. 2 passed' <<<"$said" ||
  { echo "files-root: the two tests of root did not both run" >&2; exit 1; }
