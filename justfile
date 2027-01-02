# Lunarlight's tasks. `just` lists them.
default:
    @just --list

# The architecture tests are part of `test`: they are ordinary tests of
# `lunarlight-arch`, so the suite cannot pass without them. `arch` runs them
# alone.

# Some gates of CI are not run here. The mutants take longer on a
# developer's machine than everything else together: CI runs them on every
# pull request and every push to main, over what changed since they last
# passed, and over the whole workspace in a week of nights, and `just
# mutants` runs them by hand.
# The rest each need a tool or a backend that `ci` does not ask a machine to
# have, and each has a recipe of its own: the adapters' suites against their
# backends (`postgres`, `dynamodb`, `workerd`, `wasmtime`, `spin`,
# `deno-kv`), the conformance suite of TUF clients, which needs a Python
# and faketime (`tuf`), the TypeScript packages (`ts`), the workspaces under
# standalone/ and ext-lunarlight's (`standalone`, `php-ext`), the C ABI,
# which needs cbindgen and Miri (`c`), the Python extension and packages,
# which need uv and a Python (`python`), the Go module, which needs Go and
# staticcheck (`go`), the JVM packages, which need three Javas (`jvm`), each crate built by itself (`alone`), Moth's hosts,
# which need the target of each (`moth-hosts`), the clients contract
# writes, which need node, a Python and PHP (`contract-clients`), the
# lines codegen's layouts are held to, which need the TypeScript packages
# installed (`codegen-layout`), and what runs nightly: the benchmarks
# (`bench`) and the fuzz targets (`fuzz-each`).

# `ci` starts with `smoke`, the checks that need no build.

# Everything CI's gate holds but those, stopping at the first failure.
ci: smoke clippy test coverage msrv wasm docs unused deny advisories links secrets flags unmutated vectors

# Every commit after BASE builds on its own, as CI's `commits` job asks.
commits BASE='origin/main':
    .github/scripts/commits.sh '{{BASE}}'

# What a batch passes before it is pushed, once it is reviewed: the gate,
# and each of its commits built.
before-push BASE='origin/main':
    just ci
    just commits '{{BASE}}'

# What can be checked in seconds and without a build, before every push:
# formatting, spelling, the Markdown, the line cap and the paragraph cap,
# the runners' lists of vectors, gitleaks over the commits after BASE, the
# workflows and the scripts, the scripts' tests, site.json, the sign-offs,
# prettier and ESLint, php-cs-fixer and the width of a line over the
# extension's PHP and its stubs, and the vectors rule against BASE. It needs
# what `ts` needs and PHP 8.4 with Composer, which installs the extension's
# PHP tools (bindings/php/tests/tools.sh), and builds nothing:
# `vectors-touched` reads the engines from vectors/ENGINES.

# The checks that take seconds and no build.
smoke BASE='origin/main':
    cargo fmt --all --check
    typos
    just markdown
    .github/scripts/line-cap.sh
    .github/scripts/paragraphs.py
    .github/scripts/vector_lists.py
    LOG_OPTS='{{BASE}}..HEAD' .github/scripts/kit-secrets.sh
    just workflows
    just scripts
    just site
    .github/scripts/signed-off.sh
    pnpm --dir packages/ts install --frozen-lockfile --prefer-offline
    pnpm --dir packages/ts run lint
    pnpm --dir packages/ts run format
    php "$(bindings/php/tests/tools.sh)/php-cs-fixer" check --config=bindings/php/tests/format.php --diff
    php bindings/php/tests/width.php bindings/php packages/php/lunarlight
    .github/scripts/vectors-touched.sh '{{BASE}}'

# Formatting, checked and not rewritten.
fmt:
    cargo fmt --all --check

# A feature that is off by default is code too (`problem` in http, `index`
# in problem, `js` in clock and rand), so clippy, the suite, the coverage
# floor, the mutants and the oldest toolchain all take `--all-features`.
# A crate must also build without them, so clippy reads the default features
# first and the oldest toolchain checks them.

# Clippy, pedantic, with every warning an error, without and with features.
# markdown reads HTML without its parser, the build its `html` feature
# promises, so its tests build that way too. Every fuzz target is built as
# well, on the stable toolchain, so a change that breaks one fails here and
# not at the night's fuzzing.
clippy:
    cargo clippy --workspace --all-targets --locked --keep-going -- -D warnings
    cargo clippy --workspace --all-targets --all-features --locked --keep-going -- -D warnings
    cargo clippy -p lunarlight-markdown --no-default-features --features html --all-targets --locked --keep-going -- -D warnings
    cargo check --manifest-path fuzz/Cargo.toml --target-dir target --bins --locked --keep-going

# nextest runs each test in a process of its own. It runs no doctest, so
# cargo test runs those beside it: an example in a doc comment is a promise
# to the reader, and a `compile_fail` one is a rule only the compiler holds.
# ext-lunarlight builds lunarlight-activitypub with serde_json's
# `preserve_order` on, which keeps an object's keys in the order they came
# in, so its suite runs a second time with that feature.

# The suite, the architecture tests among it, and those again by name, so
# a filter that ever left them out of the suite fails here. markdown's runs
# a second time with HTML alone, which its `html` feature promises reads
# without the parser.
test:
    cargo nextest run --workspace --all-features --locked --profile ci
    cargo nextest run --all-features --locked --profile ci -p lunarlight-activitypub --features serde_json/preserve_order
    cargo nextest run --locked --profile ci -p lunarlight-markdown --no-default-features --features html --all-targets
    cargo test --doc --workspace --all-features --locked
    cargo nextest run --all-features --locked --profile ci -p lunarlight-arch --test arch

# The architecture tests alone: layering, runtimes, sources, vector format.
arch:
    cargo nextest run --all-features --locked --profile ci -p lunarlight-arch

# The floor is 100% of the lines the host compiles, over every crate, the
# architecture tooling and its binary included; the glue for wasm32 alone is
# held by its mutants (`unmutated`). When it fails it names each line
# an instance misses and leaves the whole report in coverage.txt. Arguments
# go to cargo llvm-cov: `just coverage -p lunarlight-http` measures one crate.

# Every line of the workspace is run by the suite.
coverage *ARGS:
    .github/scripts/coverage.sh {{ARGS}}

# The oldest toolchain is `rust-version` in Cargo.toml. It builds into a
# directory of its own, so it does not make the pinned toolchain rebuild
# everything afterwards.

# The suite on the oldest toolchain the workspace promises.
msrv:
    #!/usr/bin/env bash
    set -euo pipefail
    declared="$(sed -n 's/^rust-version = "\(.*\)"$/\1/p' Cargo.toml)"
    echo "msrv: ${declared}"
    RUSTUP_TOOLCHAIN="${declared}" cargo check --workspace --all-targets --locked --keep-going --target-dir target/msrv
    RUSTUP_TOOLCHAIN="${declared}" cargo test --workspace --all-features --locked --target-dir target/msrv

# Without FEATURES, the gate: every core crate and the layer features of
# the `lunarlight` crate, built for both wasm32 targets. With them, the
# module of a JavaScript host built with just those (ADR-0011): `just wasm
# redact`, `just wasm engines`, or `just wasm default` for every engine, as a
# release attaches it. It prints the directory it wrote. bindings/wasm/build.sh
# names what that needs.

# Every core crate built for both wasm32 targets, or the module with FEATURES.
wasm *FEATURES:
    #!/usr/bin/env bash
    set -euo pipefail
    if [[ -z "{{FEATURES}}" ]]; then
        exec .github/scripts/wasm.sh
    fi
    built="$(bindings/wasm/build.sh "{{replace(FEATURES, ' ', ',')}}")"
    echo "wasm: the module with {{FEATURES}} is in ${built}"

# page.sh names what it needs; `just page --install` installs the wasm-bindgen
# of the version in Cargo.lock. A test says that it was skipped where no
# Chrome is on the PATH, and LUNARLIGHT_CHROME names one that is elsewhere.

# The example page of the DOM adapter, tried by keyboard in a real Chrome.
page *ARGS:
    .github/scripts/page.sh {{ARGS}}

# An app lunarlight-bundle builds, served by Moth and opened in a real Chrome.
built-app *ARGS:
    .github/scripts/built.sh {{ARGS}}

# Not part of `ci`: it installs icu4x-datagen, which downloads CLDR's data,
# and builds a module for each list of languages.

# What each of LANGUAGES adds to a wasm module that formats in it.
locale-sizes *LANGUAGES:
    python3 .github/scripts/locale_sizes.py {{LANGUAGES}}

# What a message's English and its JSON add to a wasm module of `secret` alone.
said-sizes:
    python3 .github/scripts/said_sizes.py

# Not part of `ci`: Fastly Compute's target, wasm32-wasip1, is not one the
# toolchain file installs, and moth-hosts.sh adds it with rustup.

# Each of Moth's hosts built for the target it runs on.
moth-hosts:
    .github/scripts/moth-hosts.sh

# Not part of `ci`: it needs what `php-ext` needs. FEATURES are components,
# layers or `default`, which is every component the extension carries, as a
# release attaches it (ADR-0011): `just ext redact,webhook`, `just ext
# engines`. It prints where the library is, which PHP loads with
# `php -d extension=<that>/lunarlight.so`.

# ext-lunarlight built for release with FEATURES alone.
ext FEATURES='default':
    #!/usr/bin/env bash
    set -euo pipefail
    built="$(bindings/php/build.sh "{{replace(FEATURES, ' ', ',')}}")"
    echo "ext: ext-lunarlight with {{FEATURES}} is ${built}/lunarlight.so"

# It needs cbindgen at the version .github/tools.json pins, and rustup for
# `miri`, which installs the nightly toolchain pinned there. c.sh names the steps: `just c write`
# writes bindings/c/lunarlight.h again.

# The C ABI: its header, its native and wasm32 builds, and Miri.
c *STEPS:
    .github/scripts/c.sh {{STEPS}}

# It needs node, wac, wasmtime and Python 3.10 or later. wit.sh names the
# steps, `vectors` and `example`.

# The WIT component: its vectors under wasmtime, and its example in Python.
wit *STEPS:
    .github/scripts/wit.sh {{STEPS}}

# Not part of `ci`, and part of CI: it needs cargo-hack, which takes the
# dev-dependencies out of every Cargo.toml while it runs and puts them back
# when it ends, so nothing else may build or commit meanwhile. `just alone
# lunarlight-http` takes one crate, and `--on host` one place; alone.sh
# names them.

# Each crate checked by itself with clippy, once for each of its features.
alone *ARGS:
    .github/scripts/alone.sh {{ARGS}}

# The advisories are a recipe of their own, so one published today does
# not hide what this one says.

# Every crate of every workspace uses each dependency it names.
unused:
    cargo machete --with-metadata .

# Licences, bans and sources of every dependency.
deny:
    cargo deny --locked check bans licenses sources

# Every lockfile git tracks: each Cargo.lock by cargo deny and by cargo
# audit, by the deny.toml nearest above it, the pnpm, npm and Composer ones
# by their own tools. It needs pnpm, npm and Composer, and asks the network.

# The advisories against every lockfile, yanked crates among them.
advisories:
    .github/scripts/advisories.sh

# Every crate's API documentation, with every warning an error.
docs:
    RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps --all-features --locked --keep-going

# Spelling.
typos:
    typos

# Every link in the Markdown. It asks the network. `just links --since
# origin/main` asks those the change adds alone, as a pull request's run does
# (links.sh).
links *ARGS:
    .github/scripts/links.sh {{ARGS}}

# The rules are in .markdownlint.jsonc. What git ignores is not read.

# The Markdown, dot-directories included.
markdown:
    markdownlint-cli2 '**/*.md' '!target/**' '!**/node_modules/**' '!**/vendor/**' '!.claude/**' '!.planning/**' '!vectors/*/**' '!**/fixtures/**' '!examples/ci/**'

# Lockfiles, images and vectors are not counted.

# No tracked file is longer than 1000 lines.
lines:
    .github/scripts/line-cap.sh

# Tables, lists, code and HTML are not counted, nor the to-do lists.

# No paragraph of prose in the Markdown fills more than six lines.
paragraphs:
    .github/scripts/paragraphs.py

# No runner keeps a list of the vectors it passes over, and every language
# SPEC.md 2.3 says carries a component has a runner of its vectors.
vector-lists:
    .github/scripts/vector_lists.py

# gitleaks reads the history, so a secret that was committed and then removed
# is still found. `.gitleaks.toml` holds what is allowed, and why.

# No secret in any commit, read as the kit's secrets tier reads it.
secrets:
    .github/scripts/kit-secrets.sh

# The commits before the check was made carry no sign-off and are not
# rewritten, so it starts after the last of them, which the script names.

# Every commit since the check began ends with its author's sign-off.
signed-off:
    .github/scripts/signed-off.sh

# shellcheck reads every script git tracks, so a new one is read without
# being added to a list.

# The workflows and the scripts, checked without the network.
workflows:
    actionlint
    zizmor --offline .
    git ls-files -z '*.sh' | xargs -0 shellcheck

# pins.py names each hand pin that has a newer release, and each data file
# made from an older IANA registry or CLDR than the newest, or of another
# Unicode than its regenerate.py reads at. It runs weekly
# in CI (pins.yml) and asks GitHub, the image registry and IANA, so only
# its reading of the pins is tested here.

# site.json is written from the sources, and holds to its schema and its
# references. It builds nothing, and writes nothing unless given a file.

# The site's file of this commit, checked: `just site "$TMPDIR/site.json"` keeps
# it, or a path inside the repository.
site OUT='':
    #!/usr/bin/env bash
    set -euo pipefail
    if [[ -n "{{OUT}}" ]]; then python3 .github/scripts/site_json.py write "{{OUT}}"; else python3 .github/scripts/site_json.py check; fi

# The tests of the scripts that decide something.
scripts:
    python3 -m unittest discover .github/scripts

# It needs cargo-mutants and cargo-hack installed. It builds nothing.

# The flags the scripts pass to cargo-mutants and cargo-hack, asked of each.
flags:
    python3 .github/scripts/flags.py

# It needs cargo-mutants installed. It builds nothing.

# Names each function of the glue for wasm32 that has no mutant.
unmutated:
    python3 .github/scripts/mutants-wasm.py unmutated

# Not part of `ci`, and part of CI: see the note above `ci`. A crate with
# nothing to mutate passes. `just mutants lunarlight-redact` takes one
# crate, and what follows goes to cargo-mutants: `just mutants --list`.
# `just mutants --wasm` takes the glue .cargo/mutants-wasm.toml lists alone,
# built for its wasm target and tested in its host, and `just mutants
# --host` the rest.

# Every mutant of the workspace, or of one crate, noticed by a test.
mutants PACKAGE='' *ARGS:
    .github/scripts/mutants.sh {{PACKAGE}} {{ARGS}}

# A push's mutants are dealt over a shard for about every 150 of them, up
# to 128 (ci.yml's mutants-most), so a push past about 19,200 carries the
# rest to the next. This lists them without building anything: the mutants the
# commits after BASE bring, read from a copy of HEAD, so what is not committed
# is not counted.

# How many mutants the commits after BASE bring.
mutants-count BASE='origin/main':
    #!/usr/bin/env bash
    set -euo pipefail
    here="$(mktemp -d)"
    trap 'rm -rf "$here"' EXIT
    git diff '{{BASE}}' HEAD > "$here/change.diff"
    mkdir "$here/tree"
    git archive HEAD | tar -x -C "$here/tree"
    cargo mutants --dir "$here/tree" --workspace --list --in-diff "$here/change.diff" | wc -l

# Not part of `ci`, and part of CI: each needs a backend `ci` does not ask
# a machine to have. The tests are ignored unless they are asked for, and
# these ask for them.

# ADDRESS is the server's. The default is the one the crate's documentation
# starts with docker.

# The Postgres adapter, and the native host's queues over it, against a
# real server; and the native hosts, the process and the custom handler of
# Azure Functions, asked the shared suite of every host, which needs node.
postgres ADDRESS='postgres://postgres:lunarlight@localhost/postgres?sslmode=disable':
    LUNARLIGHT_TEST_POSTGRES='{{ADDRESS}}' cargo nextest run --locked -p lunarlight-store-postgres -p lunarlight-moth-tokio -p lunarlight-moth-azure --run-ignored only

# workerd.sh finds the crates and names what the run needs. `just workerd
# --install` builds the wasm-bindgen of the version in Cargo.lock.

# The adapters for Cloudflare Workers inside workerd.
workerd *ARGS:
    .github/scripts/workerd.sh {{ARGS}}

# ADDRESS is the host and port of DynamoDB Local, which docker starts with
# `docker run --rm -p 8000:8000 amazon/dynamodb-local`.

# The DynamoDB adapter against DynamoDB Local, and Moth's Lambda host
# asked the shared suite of every host in Lambda's runtime interface
# emulator, which needs node and aws-lambda-rie.
dynamodb ADDRESS='localhost:8000':
    LUNARLIGHT_TEST_DYNAMODB='{{ADDRESS}}' cargo nextest run --locked -p lunarlight-store-dynamodb -p lunarlight-moth-lambda --run-ignored only

# It needs node, wac and wasmtime. wasmtime.sh finds the crates, and what
# follows goes to nextest.

# The Spin adapters' suites and the WIT component's, under wasmtime.
wasmtime *ARGS:
    .github/scripts/wasmtime.sh {{ARGS}}

# It needs node, Spin 4.4.0 with its cron trigger 0.6.9, and a Postgres
# server at ADDRESS, as `just postgres` does. wasmtime hosts a key-value
# store without the swap the adapter's conditional writes are made of, so
# this suite is served by Spin itself.

# The Spin store adapter's suites as a component, Moth's example application
# with its cron trigger, and the language-model adapter's checks over a model
# server of their own, served by Spin.
spin ADDRESS='postgres://postgres:lunarlight@localhost/postgres?sslmode=disable':
    LUNARLIGHT_TEST_POSTGRES='{{ADDRESS}}' .github/scripts/hosted.sh spin

# It needs deno and the wasm-bindgen of the version in Cargo.lock, which
# `just deno-kv --install` builds, and the network: it downloads the archive
# of every pin of lunarlight-bundle, some hundred megabytes.

# The Deno KV adapter inside Deno, and a crate built by lunarlight-bundle, run there and served.
deno-kv *ARGS:
    .github/scripts/hosted.sh deno {{ARGS}}
    LUNARLIGHT_TEST_APP="${TMPDIR:-/tmp}/lunarlight-app" cargo nextest run --locked -p lunarlight-bundle --run-ignored only
    LUNARLIGHT_TEST_APP="${TMPDIR:-/tmp}/lunarlight-app" cargo nextest run --locked -p lunarlight-moth-spa --run-ignored only

# It needs node 22.13 or later, whose SQLite the fakes of D1 and a Durable
# Object are made of, and the wasm-bindgen of the version in Cargo.lock,
# which `just node --install` installs.

# The glue whose tests run in Node: a page's DOM, WebCrypto, and the bindings
# of R2, D1 and a Durable Object over fakes of them.
node *ARGS:
    .github/scripts/hosted.sh node {{ARGS}}

# It needs node 22.18 or later, a Python of 3.12 or later and PHP 8.4 or
# later.

# The clients contract writes in Python, PHP and TypeScript, each
# compiled and run by its language's own program, node for TypeScript, and
# testkit's limit on a script that node runs.
contract-clients:
    cargo nextest run --locked -p lunarlight-contract -p lunarlight-testkit --run-ignored only

# It needs a Python of 3.11 or later, whose pip installs what the suite asks
# for, so run it in a virtual environment; faketime; and the network, as it
# downloads the suite.

# lunarlight-tuf held to the conformance suite of TUF clients.
tuf:
    .github/scripts/tuf-suite.sh

# It needs macOS, which mounts an image of each format for it.

# Files and claims on exFAT and FAT32, as an external drive has them.
disks:
    .github/scripts/disks.sh

# It needs the pinned toolchain's rustfmt and the TypeScript packages'
# Prettier, each at the version codegen_layout.py names. `just
# codegen-layout ''` writes the file.

# The lines codegen's layouts are held to, written again by rustfmt and
# Prettier and compared with crates/lunarlight-codegen/tests/fixtures/layout.json.
codegen-layout ARGS='--check':
    python3 .github/scripts/codegen_layout.py {{ARGS}}

# Not part of `ci`, and part of CI: each is a workspace of its own, whose
# tests run in the Viceroy install-tool.sh pins, on wasm32-wasip1, and
# egress-fastly's and moth-fastly's suites in Viceroy need node as well.
# standalone.sh names the
# steps: `just standalone lunarlight-store-fastly-kv fmt clippy` runs two
# of one, and `just standalone` every step but the mutants of each
# workspace lunarlight-arch's table lists, as CI does. The mutants are
# made in place, so only CI runs them.

# The gates of one workspace under standalone/, or of every one.
standalone NAME='' *STEPS:
    #!/usr/bin/env bash
    set -euo pipefail
    if [[ -n "{{NAME}}" ]]; then
        exec .github/scripts/standalone.sh "{{NAME}}" {{STEPS}}
    fi
    names="$(cargo run --quiet --locked -p lunarlight-arch -- standalone)"
    for name in ${names}; do
        .github/scripts/standalone.sh "${name}"
    done

# Not part of `ci`, and part of CI: ext-lunarlight is a workspace of its
# own, which builds against PHP 8.4 with php-config and against libclang.
# php-ext.sh names the steps: `just php-ext vectors` runs one. CI runs it on
# PHP 8.4 and 8.5.

# The gates of ext-lunarlight's workspace.
php-ext *STEPS:
    .github/scripts/php-ext.sh {{STEPS}}

# Not part of `ci`, and part of CI: lunarlight-native is a workspace of its
# own, which PyO3 builds against a Python, and the packages over it are a
# uv workspace. python.sh names the steps: `just python vectors` runs one.

# The gates of lunarlight-native and the Python packages.
python *STEPS:
    .github/scripts/python.sh {{STEPS}}

# Not part of `ci`, and part of CI: it needs the Go packages/go/go.mod pins,
# staticcheck at the version .github/tools.json pins, and the Rust toolchain
# the engine is built with. go.sh names the steps: `just go wasm vectors`
# builds the engine and runs the tests.

# The Go module: its engine built and embedded, and its gates.
go *STEPS:
    .github/scripts/go.sh {{STEPS}}

# Not part of `ci`, and part of CI: it needs Swift 6.3, or Docker with
# `just swift container fmt vectors`, and the Rust toolchain the engine is
# built with. swift.sh names the steps: `just swift engine vectors` builds the
# engine and runs the tests. A Mac needs Xcode.

# The Swift package: its engine built, and its gates.
swift *STEPS:
    .github/scripts/swift.sh {{STEPS}}

# Not part of `ci`, and part of CI: it needs a Java 11 and a Java 25, and a
# Java from 17 on to run Gradle. jvm.sh names the steps; `just jvm android`
# answers the vectors on an emulator, on Linux.

# The JVM packages: their engine compiled to bytecode, and their gates.
jvm *STEPS:
    .github/scripts/jvm.sh {{STEPS}}

# The shared vectors through every implementation that exists.
vectors:
    vectors/run.sh

# Not part of `ci`, and part of CI: it needs Node and pnpm. `just ts workerd`
# and `just ts mutants` take another script of packages/ts/package.json. CI
# runs `check` and `workerd` on every change, `mutants` over the lines each
# change brings (ts-mutants.sh), and every mutant nightly.

# The TypeScript packages: types, lint, formatting, coverage and sizes.
ts STEP='check':
    pnpm --dir packages/ts install --frozen-lockfile
    pnpm --dir packages/ts run {{STEP}}

# Part of `smoke`, against origin/main: what is not pushed yet is what it
# reads, uncommitted work included. CI runs it on a pull request against
# its base, and on a push against the last commit where it passed.

# Fails when an engine changed since BASE and its vectors did not.
vectors-touched BASE='origin/main':
    .github/scripts/vectors-touched.sh {{BASE}}

# Not part of `ci`, and part of CI, nightly: a time depends on the machine
# and on what else it is doing, so it is no gate of a change. A benchmark
# holds its own bound and fails over it: `full_pass` of lunarlight-facts
# reads a large application's sources in the seconds SPEC 4 gives it.

# The benchmarks, each failing over its own bound, and the deepest sources on
# a wasm module's stack, which an optimised build alone is held to.
bench:
    cargo bench --locked -p lunarlight-facts --all-features --bench full_pass
    cargo test --release --locked -p lunarlight-facts --test stack

# Not part of `ci`, and part of CI, nightly and on a push for the targets of
# what it changed (fuzz.yml): it needs cargo-fuzz and the nightly toolchain
# .github/tools.json pins, which `.github/scripts/nightly.sh --install` installs.
# fuzz.sh says what counts as a finding, and what follows SECONDS goes to it:
# `just fuzz-each 60 --since origin/main` runs the targets a change reaches.

# Every fuzz target, for SECONDS each.
fuzz-each SECONDS='60' *ARGS:
    FUZZ_TOOLCHAIN="$(.github/scripts/nightly.sh)" .github/scripts/fuzz.sh {{SECONDS}} {{ARGS}}

# Not part of `ci`: it needs what `fuzz-each` does. Without
# a fuzz workspace this says so and fails.

# Fuzz one target, or list the targets.
fuzz TARGET='' *ARGS='':
    #!/usr/bin/env bash
    set -euo pipefail
    if [[ ! -f fuzz/Cargo.toml ]]; then
        echo "fuzz: there is no fuzz workspace, so there is no target to run" >&2
        exit 1
    fi
    toolchain="$(.github/scripts/nightly.sh)"
    if [[ -z "{{TARGET}}" ]]; then
        cargo "+${toolchain}" fuzz list --fuzz-dir fuzz
    else
        cargo "+${toolchain}" fuzz run --fuzz-dir fuzz "{{TARGET}}" {{ARGS}}
    fi
