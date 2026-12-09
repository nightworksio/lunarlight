#!/usr/bin/env bash
# Installs one CI tool into ~/.cargo/bin from its release, pinned by version and
# by the SHA-256 of the asset. Where a release lists checksums, the pin is the
# one it lists; where it lists none, the one first downloaded.
set -euo pipefail

# `install-tool.sh --version <tool>` prints the version pinned and installs
# nothing, for the scripts that hold a tool on the PATH to the pin.
pinned_only=""
if [[ "${1:-}" == --version ]]; then
  pinned_only=yes
  shift
fi
tool="${1:?usage: install-tool.sh <cargo-nextest|cargo-llvm-cov|cargo-deny|cargo-audit|cargo-mutants|cargo-hack|cargo-fuzz|cargo-machete|gitleaks|actionlint|zizmor|wasmtime|deno|viceroy|spin|pnpm|wasm-opt>}"

# A tool that runs from beside the files of its archive keeps the whole of
# it, and its command is linked into ~/.cargo/bin.
whole=""

case "$tool" in
  cargo-nextest)
    version="0.9.152"
    url="https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-${version}/cargo-nextest-${version}-x86_64-unknown-linux-gnu.tar.gz"
    sha256="d039b43c3e0958441b6ad0a39c8884d018b3d2e8fb9928f209074b1100b5e17a"
    member="cargo-nextest"
    ;;
  cargo-llvm-cov)
    version="0.9.2"
    url="https://github.com/taiki-e/cargo-llvm-cov/releases/download/v${version}/cargo-llvm-cov-x86_64-unknown-linux-gnu.tar.gz"
    sha256="1e0ed5c64f11e9217f7b9d7c776b3125eab26f27d49313919c909881a2fc7cff"
    member="cargo-llvm-cov"
    ;;
  cargo-deny)
    version="0.22.2"
    url="https://github.com/EmbarkStudios/cargo-deny/releases/download/${version}/cargo-deny-${version}-x86_64-unknown-linux-musl.tar.gz"
    sha256="9f831cfb5d03a5093c0810091a7bd3b5e4724a1288cbe5718d8ce8cef2590adf"
    member="cargo-deny-${version}-x86_64-unknown-linux-musl/cargo-deny"
    ;;
  cargo-audit)
    version="0.23.0"
    url="https://github.com/rustsec/rustsec/releases/download/cargo-audit%2Fv${version}/cargo-audit-x86_64-unknown-linux-gnu-v${version}.tgz"
    sha256="b77993532b253fcbf550996d7716465ec3d734d4e74e7f87bfb65a19add0fb59"
    member="cargo-audit-x86_64-unknown-linux-gnu-v${version}/cargo-audit"
    ;;
  cargo-mutants)
    version="27.1.0"
    url="https://github.com/sourcefrog/cargo-mutants/releases/download/v${version}/cargo-mutants-x86_64-unknown-linux-gnu.tar.gz"
    sha256="dfe6dc37d0342c891d2829b5a695aa57c2d0edecef7e7d0399a30cc6e206411e"
    member="cargo-mutants"
    ;;
  cargo-hack)
    version="0.6.46"
    url="https://github.com/taiki-e/cargo-hack/releases/download/v${version}/cargo-hack-x86_64-unknown-linux-gnu.tar.gz"
    sha256="ff1b9441986e494d32ce46a7c5a25af1cda3a18da2cde306b2f96dd0e7055b28"
    member="cargo-hack"
    ;;
  cargo-fuzz)
    version="0.13.2"
    url="https://github.com/rust-fuzz/cargo-fuzz/releases/download/${version}/cargo-fuzz-${version}-x86_64-unknown-linux-musl.tar.gz"
    sha256="b5b704018b63e0f151c17a057ac53b5111e1db545d1b9f72fee79f08a545931c"
    member="cargo-fuzz"
    ;;
  cargo-machete)
    version="0.10.1"
    url="https://github.com/bnjbvr/cargo-machete/releases/download/v${version}/cargo-machete-v${version}-x86_64-unknown-linux-musl.tar.gz"
    sha256="785d381985140ffa172246d82089adeb7f2eb9c774d961c48f77a4494023afb5"
    member="cargo-machete-v${version}-x86_64-unknown-linux-musl/cargo-machete"
    ;;
  gitleaks)
    version="8.30.1"
    url="https://github.com/gitleaks/gitleaks/releases/download/v${version}/gitleaks_${version}_linux_x64.tar.gz"
    sha256="551f6fc83ea457d62a0d98237cbad105af8d557003051f41f3e7ca7b3f2470eb"
    member="gitleaks"
    ;;
  actionlint)
    version="1.7.12"
    url="https://github.com/rhysd/actionlint/releases/download/v${version}/actionlint_${version}_linux_amd64.tar.gz"
    sha256="8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8"
    member="actionlint"
    ;;
  zizmor)
    version="1.33.1"
    url="https://github.com/zizmorcore/zizmor/releases/download/v${version}/zizmor-x86_64-unknown-linux-gnu.tar.gz"
    sha256="3e6a301c7a820a2501915f5a9de8c0486da82bdec7965f068477538a98743d43"
    member="zizmor"
    ;;
  wasmtime)
    version="51.0.1"
    url="https://github.com/bytecodealliance/wasmtime/releases/download/v${version}/wasmtime-v${version}-x86_64-linux.tar.xz"
    sha256="8c811009ab8a6eb455848db88de26b4f907fda6369327eb8f836e2c1c05f48f8"
    member="wasmtime-v${version}-x86_64-linux/wasmtime"
    ;;
  deno)
    version="2.9.8"
    url="https://github.com/denoland/deno/releases/download/v${version}/deno-x86_64-unknown-linux-gnu.zip"
    sha256="e890975bc2549807bbcc0b584ffafda72cc7c93349dd99c80483dd784f6c4609"
    member="deno"
    ;;
  # Exactly this one: lunarlight-store-fastly-kv says what this version does
  # with a race, and its tests run in it.
  viceroy)
    version="0.23.0"
    url="https://github.com/fastly/Viceroy/releases/download/v${version}/viceroy_v${version}_linux-amd64.tar.gz"
    sha256="d2e3e304958c5157cc3a06cc16318ca6f263d0573f37de4ddf3955636d3f96b6"
    member="viceroy"
    ;;
  # Exactly this one: it is the Spin that lunarlight-store-spin's suite is
  # served by, and its key-value store is the one the adapter is held to.
  spin)
    version="4.3.0"
    url="https://github.com/spinframework/spin/releases/download/v${version}/spin-v${version}-linux-amd64.tar.gz"
    sha256="3fa861347fa3da44f4350d937a8e3d3749b5a3309717104f858ea5c627db5ac7"
    member="spin"
    ;;
  # The version is the `packageManager` of packages/ts/package.json, and
  # test_pins.py holds the two together. The command reads its dist/
  # directory from beside it.
  pnpm)
    version="11.5.0"
    url="https://github.com/pnpm/pnpm/releases/download/v${version}/pnpm-linux-x64.tar.gz"
    sha256="d45c4338299cae5b7fcaf5e95294643edb10de98258fc0b1d566ffa00b0c353c"
    member="pnpm"
    whole="yes"
    ;;
  # Exactly this one: bindings/wasm/build.sh shrinks the module with it and
  # refuses another, since each module's budget is measured with it. The
  # release of 134 is tagged `version_134.a`, and the command is linked
  # statically.
  wasm-opt)
    version="134.a"
    url="https://github.com/WebAssembly/binaryen/releases/download/version_${version}/binaryen-version_${version}-x86_64-linux.tar.gz"
    sha256="1d36402f83ccef82f7d53ed5cc4a1f55b73b4e9e141e469397cdcdc33d46f6dd"
    member="binaryen-version_${version}/bin/wasm-opt"
    ;;
  *)
    echo "no pin for ${tool}" >&2
    exit 2
    ;;
esac

if [[ -n "$pinned_only" ]]; then
  echo "$version"
  exit 0
fi
if [[ -z "$member" ]]; then
  archive="${RUNNER_TEMP:-/tmp}/${tool}"
else
  archive="${RUNNER_TEMP:-/tmp}/${tool}.${url##*.}"
fi
curl -sSfL --proto '=https' --tlsv1.2 --retry 3 --retry-delay 2 --retry-all-errors -o "$archive" "$url"
sha256sum --check --strict <<<"${sha256}  ${archive}"
mkdir -p "${HOME}/.cargo/bin"
if [[ -n "$whole" ]]; then
  mkdir -p "${HOME}/.cargo/${tool}"
  tar xzf "$archive" -C "${HOME}/.cargo/${tool}"
  ln -sf "${HOME}/.cargo/${tool}/${member}" "${HOME}/.cargo/bin/${tool}"
else
  case "$archive" in
    "${RUNNER_TEMP:-/tmp}/${tool}") install -m 0755 "$archive" "${HOME}/.cargo/bin/${tool}" ;;
    *.zip) unzip -o -j "$archive" "$member" -d "${HOME}/.cargo/bin" ;;
    *.xz) tar xJf "$archive" -C "${HOME}/.cargo/bin" --strip-components="$(tr -cd '/' <<<"$member" | wc -c)" "$member" ;;
    *) tar xzf "$archive" -C "${HOME}/.cargo/bin" --strip-components="$(tr -cd '/' <<<"$member" | wc -c)" "$member" ;;
  esac
fi
rm -f "$archive"
echo "${tool} ${version}"
