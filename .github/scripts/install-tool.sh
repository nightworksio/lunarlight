#!/usr/bin/env bash
# Installs one CI tool into ~/.cargo/bin from its release, pinned by version and
# by the SHA-256 of the asset in .github/tools.json, the manifest every reader
# of the pins takes them from. Where a release lists checksums, the pin is the
# one it lists; where it lists none, the one first downloaded.
#
# The asset is the build for this system, as `uname -sm` names it: a pin's own
# url, sha256 and member on Linux on x86_64, and the entry of its `platforms`
# for `<os>-<arch>` elsewhere, `linux-aarch64`, `darwin-aarch64` or
# `windows-x86_64`. A tool with no build for the system is refused before
# anything is downloaded.
set -euo pipefail

# `install-tool.sh --version <tool>` prints the version pinned and installs
# nothing, for the scripts that hold a tool on the PATH to the pin.
pinned_only=""
if [[ "${1:-}" == --version ]]; then
  pinned_only=yes
  shift
fi
# What the script runs, asked for before any of it is, so a system short of
# one is told which rather than that the manifest pins no such tool. An
# image such as rust:1 has no jq.
needed() {
  local need
  for need in "$@"; do
    command -v "$need" >/dev/null || {
      echo "install-tool: ${need} is not on the PATH, and installing a tool needs it" >&2
      exit 4
    }
  done
}
needed jq
if [[ -z "$pinned_only" ]]; then
  needed curl tar
fi
manifest="$(dirname "${BASH_SOURCE[0]}")/../tools.json"
tool="${1:?usage: install-tool.sh [--version] <tool>, a tool .github/tools.json names}"
pin="$(jq -ce --arg tool "$tool" '.tools[$tool]' "$manifest")" || {
  echo "no pin for ${tool}" >&2
  exit 2
}
version="$(jq -r .version <<<"$pin")"

if [[ -n "$pinned_only" ]]; then
  echo "$version"
  exit 0
fi

# This system as the manifest names it: the kernel in lower case, and the
# machine as Linux names it, which macOS calls arm64. The bash of a Windows
# runner is Git's, which names itself with Windows' own version.
read -r os arch <<<"$(uname -sm)"
os="$(tr '[:upper:]' '[:lower:]' <<<"$os")"
case "$os" in
  mingw64_nt-* | msys_nt-*) os=windows ;;
  # Any other kernel is named as it names itself.
  *) ;;
esac
case "$arch" in
  arm64) arch=aarch64 ;;
  amd64) arch=x86_64 ;;
  # Any other machine is named as Linux names it already.
  *) ;;
esac
platform="${os}-${arch}"
if [[ "$platform" != linux-x86_64 ]]; then
  asset="$(jq -ce --arg platform "$platform" '.platforms[$platform] // empty' <<<"$pin")" || {
    built="$(jq -r '["linux-x86_64"] + (.platforms // {} | keys) | join(", ")' <<<"$pin")"
    echo "install-tool: ${tool} ${version} has no build for ${platform}, only for ${built}" >&2
    exit 3
  }
  pin="$(jq -c --argjson asset "$asset" '. + $asset' <<<"$pin")"
fi
url="$(jq -r '.url | gsub("\\{version\\}"; $version)' --arg version "$version" <<<"$pin")"
sha256="$(jq -r .sha256 <<<"$pin")"
member="$(jq -r '.member | gsub("\\{version\\}"; $version)' --arg version "$version" <<<"$pin")"
# A tool that runs from beside the files of its archive keeps the whole of
# it, and its command is linked into ~/.cargo/bin.
whole="$(jq -r 'if .whole then "yes" else "" end' <<<"$pin")"

if [[ -z "$member" ]]; then
  archive="${RUNNER_TEMP:-/tmp}/${tool}"
else
  archive="${RUNNER_TEMP:-/tmp}/${tool}.${url##*.}"
fi
# What checks the download and unpacks it, asked for before it is fetched.
# macOS's sha256sum has no --strict, and its shasum is the one that does.
sums=(sha256sum --check --strict)
if [[ "$os" == darwin ]]; then
  sums=(shasum -a 256 --check --strict)
fi
needed "${sums[0]}"
if [[ -z "$whole" && "$archive" == *.zip ]]; then
  needed unzip
fi
curl -sSfL --proto '=https' --tlsv1.2 --retry 3 --retry-delay 2 --retry-all-errors -o "$archive" "$url"
"${sums[@]}" <<<"${sha256}  ${archive}"
mkdir -p "${HOME}/.cargo/bin"
# tar is given what it unpacks and not its name: GNU's reads the `D:` a path
# begins with on Windows as another machine's.
if [[ -n "$whole" ]]; then
  mkdir -p "${HOME}/.cargo/${tool}"
  tar xzf - -C "${HOME}/.cargo/${tool}" <"$archive"
  ln -sf "${HOME}/.cargo/${tool}/${member}" "${HOME}/.cargo/bin/${tool}"
else
  case "$archive" in
    "${RUNNER_TEMP:-/tmp}/${tool}") install -m 0755 "$archive" "${HOME}/.cargo/bin/${tool}" ;;
    *.zip) unzip -o -j "$archive" "$member" -d "${HOME}/.cargo/bin" ;;
    *.xz) tar xJf - -C "${HOME}/.cargo/bin" --strip-components="$(tr -cd '/' <<<"$member" | wc -c)" "$member" <"$archive" ;;
    *) tar xzf - -C "${HOME}/.cargo/bin" --strip-components="$(tr -cd '/' <<<"$member" | wc -c)" "$member" <"$archive" ;;
  esac
fi
rm -f "$archive"
echo "${tool} ${version}"
