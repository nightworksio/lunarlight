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
# No step needs the one before it, so each runs whatever another said, and so
# does each check within one; the run ends red with a list of those that
# failed (steps.sh).
#
# vectors builds the extension into the packages' environment, as uv builds
# it with maturin, afresh each time, since the engines it is built from lie
# outside the directory uv watches, and runs every package's tests, which answer the vectors
# of each component and show that nothing prints a secret. lint is ruff
# over the packages and the extension's own Python, all by the packages'
# configuration, since ruff would find none above the extension's, and
# mypy, strict, over each package with its tests. features is clippy once with each feature
# alone, by cargo hack, so a component a build takes alone builds clean by
# itself; it goes on past one that fails, and cargo hack ends by naming each
# that did. It needs uv, and features needs cargo-hack.
#
# coverage is the vectors step's tests under coverage.py (pytest-cov): every
# line of each package, and of the extension's Python glue, must have run,
# by packages/python/pyproject.toml's [tool.coverage]. mutants is Cosmic
# Ray over the packages' sources, each mutant made in place and the tests of
# its package run with it; one they do not notice fails the step, and so
# does one whose tests run past the timeout, five times the package's
# unmutated run and a minute at least. It takes the mutants of SHARD of
# SHARDS (0 of 1 where they are unset), each file's dealt over every shard
# (python-mutants.py); and where BASE names a commit, only those of the files
# changed since it. With no such file it says so and passes. A mutant no test can notice is named with its reason in
# packages/python/mutants.toml (python-mutants.py). python.yml mutates a
# change in the shards the shards step prints, eight for each file of it up
# to 32, and whole.yml every file over a week of nights. Both build the
# extension as the vectors step does, so `check` leaves them out.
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

# shellcheck source=steps.sh
. .github/scripts/steps.sh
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

# The files of packages/*/src the step mutates, relative to packages/python: every one, or those BASE's change added or changed.
mutable() {
  if [[ -n "${BASE:-}" ]]; then
    git diff --name-only --relative --diff-filter=d "$BASE" HEAD -- .
  else
    git ls-files -- .
  fi | grep -E '^[^/]+/src/.+[.]py$' | LC_ALL=C sort
}

# Cosmic Ray's configuration: <paths, each quoted> <timeout> <the tests>.
configured() {
  cat <<TOML
[cosmic-ray]
module-path = [$1]
timeout = $2
excluded-modules = []
test-command = "$3"

[cosmic-ray.distributor]
name = "local"
TOML
}

# Cosmic Ray over each package of those files: its mutants listed and this
# shard's kept (python-mutants.py), the package's tests unmutated, which must
# pass and give the timeout, then each of those mutants, and the session read
# for what survived or ran out of time.
mutated() {
  cd packages/python
  local files=() file
  while IFS= read -r file; do
    files+=("$file")
  done < <(mutable)
  if [[ "${#files[@]}" -eq 0 ]]; then
    echo "python: there is no file to mutate${BASE:+ changed since ${BASE}}"
    return
  fi
  uv sync --all-packages --locked --no-build "${own[@]}" --group mutants --reinstall-package lunarlight-native
  local work package started took timeout paths own_mutants file survived=0
  local judge=(uv run --no-sync python ../../.github/scripts/python-mutants.py)
  work="$(mktemp -d)"
  for package in $(printf '%s\n' "${files[@]}" | cut -d/ -f1 | sort -u); do
    paths=""
    for file in "${files[@]}"; do
      if [[ "${file%%/*}" == "$package" ]]; then
        paths+="${paths:+, }\"${file}\""
      fi
    done
    local tests=(python -m pytest -x -q -p no:cacheprovider "${package}/tests")
    configured "$paths" 60 "${tests[*]}" > "${work}/${package}.toml"
    uv run --no-sync cosmic-ray init "${work}/${package}.toml" "${work}/${package}.sqlite"
    own_mutants="$("${judge[@]}" deal "${work}/${package}.sqlite" "${SHARD:-0}" "${SHARDS:-1}")"
    if [[ "$own_mutants" -eq 0 ]]; then
      echo "python: ${package}: no mutant is this shard's"
      continue
    fi
    started="$(date +%s)"
    if ! uv run --no-sync "${tests[@]}" >/dev/null; then
      echo "python: the tests of ${package} fail with nothing mutated" >&2
      return 1
    fi
    took="$(($(date +%s) - started))"
    timeout="$((took * 5 > 60 ? took * 5 : 60))"
    configured "$paths" "$timeout" "${tests[*]}" > "${work}/${package}.toml"
    echo "python: ${package}: ${own_mutants} mutants, each given ${timeout} seconds"
    uv run --no-sync cosmic-ray exec "${work}/${package}.toml" "${work}/${package}.sqlite"
    "${judge[@]}" missed "${work}/${package}.sqlite" mutants.toml || survived=1
  done
  rm -rf "$work"
  return "$survived"
}

# A command run from inside the packages' workspace.
inside() {
  cd packages/python
  "$@"
}

# Every package's tests, with the extension built afresh into their
# environment, and pytest given the arguments.
tested() {
  cd packages/python
  uv sync --all-packages --locked --no-build "${own[@]}" --reinstall-package lunarlight-native
  uv run --locked --no-build "${own[@]}" pytest "$@"
}

# The extension's suite under cargo llvm-cov, and every line of it held to
# have run.
covered() {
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
}

# The extension's mutants, from inside its workspace.
native_mutated() {
  cd bindings/python
  ../../.github/scripts/kit-mutants.sh cargo mutants --in-place --no-shuffle
}

step() {
  local name="$1"
  if [[ "$name" == list ]]; then
    printf '%s\n' "${packages[@]}"
    return
  fi
  if [[ "$name" == shards ]]; then
    if [[ -n "${BASE:-}" ]] && ! git cat-file -e "${BASE}^{commit}"; then
      echo "python: ${BASE} is no commit here, so what changed since it is not known" >&2
      exit 2
    fi
    local files
    files="$(cd packages/python && { mutable || true; } | wc -l)"
    jq -cn --argjson files "$files" '[range([[$files * 8, 1] | max, 32] | min)]'
    return
  fi
  echo "python: ${name}"
  case "$name" in
    fmt)
      try "fmt of the Rust" cargo fmt --check "${manifest[@]}"
      try "fmt of the Python" inside uv run --locked --no-build --only-group lint ruff format --config pyproject.toml --check . ../../bindings/python/python
      ;;
    clippy) try clippy cargo clippy "${manifest[@]}" --all-targets --locked --keep-going -- -D warnings ;;
    deny) try deny cargo deny "${manifest[@]}" --locked check bans licenses sources ;;
    features) try features cargo hack clippy "${manifest[@]}" --each-feature --keep-going --all-targets --locked -- -D warnings ;;
    vectors) try vectors tested ;;
    lint)
      try "lint, ruff" inside uv run --locked --no-build --only-group lint ruff check --config pyproject.toml . ../../bindings/python/python
      # mypy reads the types in the environment uv makes, with the extension
      # built: where that fails, it fails once, and not for each package.
      if (cd packages/python && uv run --locked --no-build "${own[@]}" true); then
        try "lint, the types of the extension" inside uv run --locked --no-build "${own[@]}" mypy ../../bindings/python/python/lunarlight_native testing
        for package in "${packages[@]}"; do
          try "lint, the types of ${package}" inside uv run --locked --no-build "${own[@]}" mypy "${package}/src" "${package}/tests"
        done
      else
        failed+=("lint, the environment mypy reads the types in")
      fi
      ;;
    coverage) try coverage tested --cov --cov-report=term-missing ;;
    mutants) try mutants mutated ;;
    native-coverage) try native-coverage covered ;;
    native-mutants) try native-mutants native_mutated ;;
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
tried python
