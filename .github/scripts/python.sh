#!/usr/bin/env bash
# The gates of lunarlight-native, the Python extension, and of the Python
# packages over it. The extension is a workspace of its own under
# bindings/python, because PyO3 builds against a Python, which no gate of
# the main workspace asks a machine to have; each cargo step here reads it
# by its manifest, by the main workspace's rustfmt.toml, clippy.toml and
# deny.toml, which cargo deny finds as the nearest above the manifest. The
# packages are one uv workspace under packages/python, whose lockfile pins
# every tool they are tested, linted and typed with. The advisories of both
# lockfiles are advisories.sh's, which reads every lockfile git tracks.
#
# usage: python.sh [<step>...]
#   fmt clippy deny features vectors lint, in the order given. `check`, the
#   default, is every step but features. `list` prints the packages, one to
#   a line, for the workflows that install or build each.
#
# vectors builds the extension into the packages' environment, as uv builds
# it with maturin, afresh each time, since the engines it is built from lie
# outside the directory uv watches, and runs every package's tests, which answer the vectors
# of each component and show that nothing prints a secret. lint is ruff
# over the packages and the extension's own Python, all by the packages'
# configuration, since ruff would find none above the extension's, and
# mypy, strict, over each package with its tests. features is clippy once with each feature
# alone, by cargo hack, so a component a build takes alone builds clean by
# itself. It needs uv, and features needs cargo-hack.
#
# uv builds no package from an index (--no-build), so no setup script of
# one runs: each comes as a wheel the lockfile pins. The packages built are
# the kit's own, the extension with maturin and each member, which `own`
# names to uv as packages to build from source; ruff needs none of them.
set -euo pipefail

cd "$(dirname "$0")/../.."

manifest=(--manifest-path bindings/python/Cargo.toml)

# The packages: the members of the uv workspace, which uv itself reads, so a
# package added there is linted, tested and built by every step and workflow
# that lists them, and by none that does not.
members() {
  awk '
    /^\[/ { workspace = ($0 == "[tool.uv.workspace]") }
    workspace && /^members[[:space:]]*=/ { reading = 1 }
    reading {
      line = $0
      sub(/^members[[:space:]]*=[[:space:]]*\[/, "", line)
      ended = sub(/\].*$/, "", line)
      count = split(line, names, ",")
      for (i = 1; i <= count; i++) {
        name = names[i]
        gsub(/["[:space:]]/, "", name)
        if (name != "") print name
      }
      if (ended) reading = 0
    }' packages/python/pyproject.toml
}
packages=()
while IFS= read -r package; do
  packages+=("$package")
done < <(members)
if [[ "${#packages[@]}" -eq 0 ]]; then
  echo "python: packages/python/pyproject.toml names no member of its workspace" >&2
  exit 2
fi

# The kit's own packages, by the names uv knows them by: the extension and
# each member, as its pyproject.toml names it.
own=(--no-binary-package lunarlight-native)
for package in "${packages[@]}"; do
  own+=(--no-binary-package "$(awk -F'"' '/^name = /{ print $2; exit }' "packages/python/${package}/pyproject.toml")")
done

step() {
  local name="$1"
  if [[ "$name" == list ]]; then
    printf '%s\n' "${packages[@]}"
    return
  fi
  echo "python: ${name}"
  case "$name" in
    fmt)
      cargo fmt --check "${manifest[@]}"
      (cd packages/python && uv run --locked --no-build --only-group lint ruff format --config pyproject.toml --check . ../../bindings/python/python)
      ;;
    clippy) cargo clippy "${manifest[@]}" --all-targets --locked -- -D warnings ;;
    deny) cargo deny "${manifest[@]}" --locked check bans licenses sources ;;
    features) cargo hack clippy "${manifest[@]}" --each-feature --all-targets --locked -- -D warnings ;;
    vectors)
      (cd packages/python && uv sync --all-packages --locked --no-build "${own[@]}" --reinstall-package lunarlight-native \
        && uv run --locked --no-build "${own[@]}" pytest)
      ;;
    lint)
      (
        cd packages/python
        uv run --locked --no-build --only-group lint ruff check --config pyproject.toml . ../../bindings/python/python
        uv run --locked --no-build "${own[@]}" mypy ../../bindings/python/python/lunarlight_native testing
        for package in "${packages[@]}"; do
          uv run --locked --no-build "${own[@]}" mypy "${package}/src" "${package}/tests"
        done
      )
      ;;
    check) for each in fmt clippy deny vectors lint; do step "$each"; done ;;
    *)
      echo "python: there is no step ${name}" >&2
      exit 2
      ;;
  esac
}

if [[ "$#" -eq 0 ]]; then
  set -- check
fi
for each in "$@"; do
  step "$each"
done
