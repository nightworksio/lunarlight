#!/usr/bin/env bash
# The gates of the Go module, packages/go (SPEC 2.3): its packages over the
# engine, the C ABI built as a module for wasm32-unknown-unknown that
# imports nothing, which wazero runs and the module embeds. The module is
# built from source here, and never committed: wasm writes it where the
# module's go:embed reads it, which .gitignore keeps out of the tree.
#
# usage: go.sh [<step>...]
#   wasm        builds the engine and writes it into the module.
#   fmt         fails where gofmt would write a file otherwise.
#   vet         go vet over every package.
#   staticcheck staticcheck, at the version .github/tools.json pins.
#   vectors     every package's tests, which answer the vectors of each
#               component and show that nothing prints a secret, under the
#               race detector, since the engine is used from several
#               goroutines at once; it takes cgo where Go's race runtime
#               does.
#   cross       builds every package for each GOOS and GOARCH Go knows,
#               with cgo off: the engine is Go and WebAssembly alone.
#   coverage    the tests of vectors, measured, under the race detector
#               as they run there: every line of the module's
#               own code must have run, internal/vectors left out, as it is
#               the tests' reader of the vectors and no part of the module
#               published (`module`).
#   mutants     every mutant of the files of SHARD of SHARDS (0 of 1
#               where they are unset), by gremlins at the version
#               .github/tools.json pins: each file whose place in the
#               sorted list is SHARD modulo SHARDS, and where BASE names a
#               commit, only those changed since it, and only the lines it
#               changed. Each mutant is tested by its package's
#               tests and those of every package that imports it. One they
#               do not notice fails, as one they do not reach does, one
#               whose tests run out of time again when run alone, and one
#               they judge only now and then. A shard with no file to
#               mutate says so and passes.
#   module <dir> writes the module as it is published into <dir>: the
#               packages without their tests, the engine, the licences and
#               the notices of the engine's crates, which cargo-about
#               writes, its links into this repository made absolute.
#   `check`, the default, is wasm fmt vet staticcheck vectors cross. CI
#   runs coverage in place of vectors, as it runs the same tests, and the
#   mutants in shards of their own.
#
# A step that needs no other runs whatever another said, and the run ends red
# with a list of those that failed (steps.sh). Without the
# engine, where wasm failed, the steps that need it are left out, and a
# module is written only where nothing before it failed.
#
# It needs the Go that packages/go/go.mod names in its toolchain line, and
# fails on another: GOTOOLCHAIN=local keeps go from fetching one.
set -euo pipefail

cd "$(dirname "$0")/../.."
# shellcheck source=steps.sh
. .github/scripts/steps.sh

module=packages/go
engine="${module}/internal/native/lunarlight.wasm"
# The components the module has a package of, and their parts: the engine it
# embeds carries these and no other, since every program that takes the
# module carries the engine whole.
carried=cassette,cloudevents,doctor,egress,hls,http,locale
carried+=,messageformat,messageformat-dates,messageformat-lists,messageformat-numbers
carried+=,openid,problem,redact,schedule,secret,session,statement,token,trace
carried+=,webauthn,webhook,webhook-id-token,webhook-sign
# A zone by its name, from the time zone database the engine carries, so a
# program reads every zone's rules as every other language does.
carried+=,zones
# No component: the redactor's patterns searched by a lazy DFA, some three
# times faster for 106 KB of the module, as nobody waits for its bytes here.
carried+=,fast-patterns
export GOTOOLCHAIN=local
export CGO_ENABLED=0

# Go is the one go.mod pins, so a new vet or a new compiler arrives in a
# commit and not on a date.
held() {
  local pinned found
  pinned="$(awk '$1 == "toolchain" { print $2 }' "${module}/go.mod")"
  found="$(go env GOVERSION 2>/dev/null || true)"
  if [[ "$found" != "$pinned" ]]; then
    echo "go: the module is built with ${pinned}, and the go on the PATH is ${found:-missing}" >&2
    exit 1
  fi
}

# How long a stranger's text takes, as a program that takes the module reads
# it: the race detector and the counters of coverage make each byte cost many
# times what it does, and would hide a text that costs seconds.
timed() {
  held
  built
  (cd "$module" && go test -count=1 -run '^TestALongTextIsReadOnceWhateverItRepeats$' ./secret)
}

# How long the tests of one package may take. Under the race detector redact's
# vectors take some ten minutes, go test's own limit, a value of 14 MB and
# each text cut at every place among them.
longest=20m

# The engine the packages embed, which no step but wasm writes.
built() {
  if [[ ! -f "$engine" ]]; then
    echo "go: ${engine} is not built; go.sh wasm builds it" >&2
    exit 1
  fi
}

# Builds every package for each platform Go knows, and names each it does not
# build for.
crossed() {
  local platform platforms missed=()
  platforms="$(go tool dist list)"
  while read -r platform; do
    echo "go: ${platform}"
    (cd "$module" && GOOS="${platform%/*}" GOARCH="${platform#*/}" go build ./...) || missed+=("$platform")
  done <<<"$platforms"
  if [[ "${#missed[@]}" -gt 0 ]]; then
    echo "go: the module does not build for ${missed[*]}" >&2
    return 1
  fi
}

# The files of the module that are mutated, tests, internal/vectors and
# testdata aside, sorted, from the paths of `git` <argument>... .
sources() {
  (cd "$module" && git "$@" -- '*.go' ':!:*_test.go' ':!:internal/vectors' ':!:testdata' | LC_ALL=C sort -u)
}

# Those of them this shard mutates: of every one, or of those BASE's change
# added or changed, each whose place in the list is SHARD modulo SHARDS. So
# each is one shard's, and those of a package, neighbours in the list, are
# dealt over as many: every package imports internal/native, so each of its
# mutants runs the whole module's tests.
mutable() {
  local listed=(ls-files)
  if [[ -n "${BASE:-}" ]]; then
    listed=(diff --name-only --relative --diff-filter=d "$BASE" HEAD)
  fi
  sources "${listed[@]}" | awk -v shard="${SHARD:-0}" -v shards="${SHARDS:-1}" '(NR - 1) % shards == shard'
}

# What a step does, which the first failure in it ends.
done_by() {
  local name="$1"
  case "$name" in
    wasm)
      LUNARLIGHT_C_FEATURES="$carried" .github/scripts/c.sh wasm
      install -m 0644 target/wasm32-unknown-unknown/release/lunarlight_c.wasm "$engine"
      ;;
    fmt)
      held
      local unformatted
      unformatted="$(cd "$module" && gofmt -l .)"
      if [[ -n "$unformatted" ]]; then
        echo "go: gofmt writes these otherwise:" >&2
        echo "$unformatted" >&2
        exit 1
      fi
      ;;
    vet)
      held
      built
      (cd "$module" && go vet ./...)
      ;;
    staticcheck)
      held
      built
      local pinned found
      pinned="$(.github/scripts/install-tool.sh --version staticcheck)"
      found="$(staticcheck -version 2>/dev/null | awk '{ print $2 }' || true)"
      if [[ "$found" != "$pinned" ]]; then
        echo "go: staticcheck ${pinned} reads the module, and the command on the PATH is ${found:-missing}; install-tool.sh staticcheck installs it" >&2
        exit 1
      fi
      (cd "$module" && staticcheck ./...)
      ;;
    vectors)
      held
      built
      (cd "$module" && CGO_ENABLED=1 go test -race -timeout="$longest" -count=1 ./...)
      ;;
    coverage)
      held
      built
      local packages profile total
      packages="$(cd "$module" && go list ./... | grep -v '/internal/vectors$' | paste -sd, -)"
      profile="$(mktemp)"
      (cd "$module" && CGO_ENABLED=1 go test -race -timeout="$longest" -count=1 -coverpkg="$packages" -coverprofile="$profile" ./...)
      total="$(cd "$module" && go tool cover -func="$profile" | awk '$1 == "total:" { print $3 }')"
      if [[ "$total" != 100.0% ]]; then
        (cd "$module" && go tool cover -func="$profile" | grep -v '100.0%$')
        rm -f "$profile"
        echo "go: the tests run ${total:-none} of the module's statements, and every one must run" >&2
        exit 1
      fi
      rm -f "$profile"
      echo "go: the tests run every statement of the module"
      ;;
    mutants)
      held
      built
      local pinned found
      pinned="$(.github/scripts/install-tool.sh --version gremlins)"
      found="$(gremlins --version 2>/dev/null | grep -oE '[0-9]+[.][0-9]+[.][0-9]+' | head -n 1 || true)"
      if [[ "$found" != "$pinned" ]]; then
        echo "go: gremlins ${pinned} mutates the module, and the command on the PATH is ${found:-missing}; install-tool.sh gremlins installs it" >&2
        exit 1
      fi
      local own others excluded=(--exclude-files '^(internal/vectors|testdata)/')
      own="$(mutable)"
      if [[ -z "$own" ]]; then
        echo "go: shard ${SHARD:-0} of ${SHARDS:-1} has no file to mutate${BASE:+ changed since ${BASE}}"
        return
      fi
      echo "go: shard ${SHARD:-0} of ${SHARDS:-1} mutates ${own//$'\n'/ }"
      # gremlins takes directories, each with all below it, and the module's
      # root is a package, so a shard's files are told by leaving out every
      # other: it holds each expression to a file's path from the module.
      others="$(LC_ALL=C comm -23 <(sources ls-files) <(echo "$own") | sed 's/[.]/\\./g' | paste -sd'|' -)"
      if [[ -n "$others" ]]; then
        excluded+=(--exclude-files "^(${others})\$")
      fi
      (cd "$module" && gremlins unleash --cross-package --threshold-efficacy 100 --threshold-mcover 100 \
        --fail-on timed-out,errored,flaky --retry-timed-out --confirm-kills 1 \
        "${excluded[@]}" ${BASE:+--diff "$BASE"} .)
      ;;
    cross)
      held
      built
      crossed
      ;;
    *) return 2 ;;
  esac
}

step() {
  local name="$1"
  echo "go: ${name}"
  case "$name" in
    wasm | fmt) ;;
    vet | staticcheck | vectors | coverage | mutants | cross)
      if ! passed wasm; then
        echo "go: ${name} is left out, as it needs the engine, which was not built"
        return
      fi
      ;;
    *)
      echo "go: there is no step ${name}" >&2
      exit 2
      ;;
  esac
  try "$name" done_by "$name"
  case "$name" in
    vectors | coverage) try "${name}, the time a long text takes" timed ;;
    *) ;;
  esac
}

# The module as it is published, in into: the packages without their tests
# and the program one of them runs, which are this repository's, with the
# engine, the licences and the notice beside them. A link into the rest of
# this repository is written as one to it on GitHub at TAG, or main, which a
# reader of the module follows.
assembled() {
  local into="${1:?usage: go.sh module <dir>}"
  built
  rm -rf "$into"
  mkdir -p "$into"
  local at="${TAG:-main}"
  (cd "$module" && git ls-files -z -- . ':!:*_test.go' ':!:internal/vectors' ':!:testdata' ':!:.gitignore') | while IFS= read -r -d '' file; do
    mkdir -p "${into}/$(dirname "$file")"
    install -m 0644 "${module}/${file}" "${into}/${file}"
  done
  install -m 0644 "$engine" "${into}/internal/native/lunarlight.wasm"
  .github/scripts/licences.py put "$into"
  .github/scripts/third_party.py bindings/c/Cargo.toml wasm32-unknown-unknown > "${into}/NOTICE-THIRD-PARTY.txt"
  local readme
  while IFS= read -r -d '' readme; do
    sed -E -i.bak 's#\]\((\.\./)+#](https://github.com/nightworksio/lunarlight/blob/'"${at}"'/#g' "$readme"
    rm -f "${readme}.bak"
  done < <(find "$into" -name README.md -print0)
  sed -E -i.bak 's#\]\(https://github.com/nightworksio/lunarlight/blob/'"${at}"'/(LICENSE-APACHE|LICENSE-MIT|NOTICE\.md)\)#](\1)#g' "${into}/README.md"
  rm -f "${into}/README.md.bak"
  echo "go: the module is written into ${into}"
}

if [[ "$#" -eq 0 ]]; then
  set -- check
fi
while [[ "$#" -gt 0 ]]; do
  case "$1" in
    check)
      for each in wasm fmt vet staticcheck vectors cross; do step "$each"; done
      shift
      ;;
    module)
      tried go
      assembled "${2:-}"
      shift 2
      ;;
    *)
      step "$1"
      shift
      ;;
  esac
done
tried go
