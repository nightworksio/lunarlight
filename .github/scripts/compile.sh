#!/usr/bin/env bash
# Whether everything compiles, and nothing else: cargo check over every
# target with every feature, in each Cargo workspace: the root's, whose
# members the bridge, the C ABI and the wasm module are, and those of their
# own, the PHP and the Python extension, the fuzz targets and the crates
# under standalone/. Each is checked whatever another said, past every crate
# that does not compile, so one run names every error; it ends red with a
# list of the workspaces that do not (steps.sh). ci.yml runs it alone where a
# run is started by hand with `jobs` set to compile.
#
# The PHP extension needs php-config and libclang. The workspaces share the
# root's target directory, as in commits.sh, so what one built of a
# dependency serves the next.
set -euo pipefail

cd "$(dirname "$0")/../.."
# shellcheck source=steps.sh
. .github/scripts/steps.sh
# shellcheck source=../../bindings/php/toolchain.sh
. bindings/php/toolchain.sh

target="${PWD}/target"

# From inside the workspace, by its own cargo configuration.
checked() {
  local workspace="$1"
  if [[ "$workspace" == bindings/php ]]; then
    needs_php_config
    finds_libclang
  fi
  cd "$workspace"
  cargo check --workspace --all-targets --all-features --locked --keep-going --target-dir "$target"
}

for lock in Cargo.lock bindings/*/Cargo.lock fuzz/Cargo.lock standalone/*/Cargo.lock; do
  workspace="$(dirname "$lock")"
  echo "compile: ${workspace}"
  try "$workspace" checked "$workspace"
done
tried compile
