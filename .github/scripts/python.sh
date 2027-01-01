#!/usr/bin/env bash
# The gates of lunarlight-native, the Python extension, and of the Python
# packages over it. The extension is a workspace of its own under
# bindings/python, because PyO3 builds against a Python, which no gate of
# the main workspace asks a machine to have; each cargo step here reads it
# by its manifest, by its own clippy.toml and by the main workspace's
# rustfmt.toml and deny.toml, which cargo deny finds as the nearest above
# the manifest. The packages are one uv workspace under packages/python, whose lockfile pins
# every tool they are tested, linted and typed with. The advisories of both
# lockfiles are advisories.sh's, which reads every lockfile git tracks.
#
# usage: python.sh [<step>...]
#   fmt clippy deny features vectors lint coverage mutants native-coverage
#   native-mutants, in the order given. `check`, the default, is fmt clippy
#   deny vectors lint. `list` prints the packages, one to a line, for the
#   workflows that install or build each.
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
# coverage is the vectors step's tests under coverage.py (pytest-cov): every
# line of each package, and of the extension's Python glue, must have run,
# by packages/python/pyproject.toml's [tool.coverage]. mutants is Cosmic
# Ray over the packages' sources, each mutant made in place and the tests of
# its package run with it; one they do not notice fails the step, and so
# does one whose tests run past the timeout, five times the package's
# unmutated run and a minute at least. It takes the files of SHARD of
# SHARDS (0 of 1 where they are unset), each file of packages/*/src whose
# place in their sorted list is SHARD modulo SHARDS; and where BASE names a
# commit, only those changed since it. A shard with no such file says so
# and passes. python.yml mutates a push's change in shards, and whole.yml
# every file over a week of nights. Both build the extension as the vectors
# step does, so `check` leaves them out.
#
# native-coverage is the extension's suite, bindings/python/tests/suite.rs,
# under cargo llvm-cov, which builds the library instrumented: the suite
# hands it to vectors.sh, which runs every package's tests with it, the
# Python they start writes its profile, and every line of the extension's
# own code must have run. The crates it reaches by path are the main
# workspace's, whose own suite holds them to every line (coverage.sh), so
# they are left out here. native-mutants is every mutant of the extension,
# made in place, each the library built again and that suite run with it,
# as python.yml's `native / mutants` tier and whole.yml's nightly share
# make them (kit-mutants.sh), with the skips of
# bindings/python/.cargo/mutants.toml. Both run from inside the extension's
# workspace, whose .cargo/config.toml builds the module as maturin does,
# and each builds it once more, so `check` leaves them out. They need
# cargo-llvm-cov and cargo-mutants, and uv.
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

# The files of packages/*/src this shard mutates, relative to
# packages/python: every one, or those BASE's change added or changed.
mutable() {
  local shard="${SHARD:-0}" shards="${SHARDS:-1}"
  if [[ -n "${BASE:-}" ]]; then
    git diff --name-only --relative --diff-filter=d "$BASE" HEAD -- .
  else
    git ls-files -- .
  fi | grep -E '^[^/]+/src/.+[.]py$' | LC_ALL=C sort \
    | awk -v shard="$shard" -v shards="$shards" '(NR - 1) % shards == shard'
}

# Cosmic Ray over each package of the shard's files: the package's tests
# unmutated first, which must pass and give the timeout, then every mutant,
# and the session read for what survived or ran out of time.
mutated() {
  cd packages/python
  local files=() file
  while IFS= read -r file; do
    files+=("$file")
  done < <(mutable)
  if [[ "${#files[@]}" -eq 0 ]]; then
    echo "python: shard ${SHARD:-0} of ${SHARDS:-1} has no file to mutate${BASE:+ changed since ${BASE}}"
    return
  fi
  uv sync --all-packages --locked --no-build "${own[@]}" --group mutants --reinstall-package lunarlight-native
  local work package started took timeout paths count file failed=0
  work="$(mktemp -d)"
  for package in $(printf '%s\n' "${files[@]}" | cut -d/ -f1 | sort -u); do
    paths=""
    count=0
    for file in "${files[@]}"; do
      if [[ "${file%%/*}" == "$package" ]]; then
        paths+="${paths:+, }\"${file}\""
        count="$((count + 1))"
      fi
    done
    local tests=(python -m pytest -x -q -p no:cacheprovider "${package}/tests")
    started="$(date +%s)"
    if ! uv run --no-sync "${tests[@]}" >/dev/null; then
      echo "python: the tests of ${package} fail with nothing mutated" >&2
      return 1
    fi
    took="$(($(date +%s) - started))"
    timeout="$((took * 5 > 60 ? took * 5 : 60))"
    cat > "${work}/${package}.toml" <<TOML
[cosmic-ray]
module-path = [${paths}]
timeout = ${timeout}
excluded-modules = []
test-command = "${tests[*]}"

[cosmic-ray.distributor]
name = "local"
TOML
    echo "python: ${package}: ${count} files to mutate, each mutant's tests given ${timeout} seconds"
    uv run --no-sync cosmic-ray init "${work}/${package}.toml" "${work}/${package}.sqlite"
    uv run --no-sync cosmic-ray exec "${work}/${package}.toml" "${work}/${package}.sqlite"
    uv run --no-sync python - "${work}/${package}.sqlite" <<'PYTHON' || failed=1
import sys

from cosmic_ray.work_db import WorkDB, use_db
from cosmic_ray.work_item import TestOutcome, WorkerOutcome

with use_db(sys.argv[1], WorkDB.Mode.open) as db:
    def said(item, why):
        return [f"{each.module_path}:{each.start_pos[0]} {each.operator_name} #{each.occurrence}: {why}"
                for each in item.mutations]

    missed = [line for item in db.pending_work_items for line in said(item, "never run")]
    count = 0
    for item, result in db.completed_work_items:
        count += 1
        if result.test_outcome == TestOutcome.SURVIVED:
            missed += said(item, "survived")
        elif result.output == "timeout":
            missed += said(item, "its tests ran out of time")
        elif result.worker_outcome not in (WorkerOutcome.NORMAL, WorkerOutcome.SKIPPED):
            missed += said(item, f"the worker ended {result.worker_outcome}")
    print(f"python: {count} mutants, {len(missed)} missed")
    for line in missed:
        print(f"  {line}")
    sys.exit(1 if missed else 0)
PYTHON
  done
  rm -rf "$work"
  return "$failed"
}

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
    coverage)
      (cd packages/python && uv sync --all-packages --locked --no-build "${own[@]}" --reinstall-package lunarlight-native \
        && uv run --locked --no-build "${own[@]}" pytest --cov --cov-report=term-missing)
      ;;
    mutants) (mutated) ;;
    native-coverage)
      (
        cd bindings/python
        mkdir -p target
        cargo llvm-cov --locked --lcov --output-path target/lcov.info \
          --ignore-filename-regex "^$(cd ../.. && pwd)/(crates|bindings/bridge)/"
        # PyO3 writes what each method is called through on the line of its
        # block's attribute, a refusal of an object of another class among
        # it, which Python makes before the extension is called. So that
        # line, which holds no code of ours, is left out.
        awk '
          /^SF:/ {
            file = substr($0, 4)
            split("", written)
            for (at = 1; (getline line < file) > 0; at++) if (line == "#[pymethods]") written[at] = 1
            close(file)
          }
          /^DA:/ { split(substr($0, 4), ran, ","); if (ran[1] in written) next }
          { print }
        ' target/lcov.info > target/lcov.ours.info
        python3 ../../.github/scripts/kit-coverage.py target/lcov.ours.info 100
      )
      ;;
    native-mutants) (cd bindings/python && ../../.github/scripts/kit-mutants.sh cargo mutants --in-place --no-shuffle) ;;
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
