#!/usr/bin/env bash
# Installs one CI tool into ~/.cargo/bin from its release, pinned by version and
# by the SHA-256 of the asset in .github/tools.json, the manifest every reader
# of the pins takes them from. Where a release lists checksums, the pin is the
# one it lists; where it lists none, the one first downloaded.
set -euo pipefail

# `install-tool.sh --version <tool>` prints the version pinned and installs
# nothing, for the scripts that hold a tool on the PATH to the pin.
pinned_only=""
if [[ "${1:-}" == --version ]]; then
  pinned_only=yes
  shift
fi
manifest="$(dirname "${BASH_SOURCE[0]}")/../tools.json"
tool="${1:?usage: install-tool.sh [--version] <tool>, a tool .github/tools.json names}"
pin="$(jq -ce --arg tool "$tool" '.tools[$tool]' "$manifest")" || {
  echo "no pin for ${tool}" >&2
  exit 2
}
version="$(jq -r .version <<<"$pin")"
url="$(jq -r '.url | gsub("\\{version\\}"; $version)' --arg version "$version" <<<"$pin")"
sha256="$(jq -r .sha256 <<<"$pin")"
member="$(jq -r '.member | gsub("\\{version\\}"; $version)' --arg version "$version" <<<"$pin")"
# A tool that runs from beside the files of its archive keeps the whole of
# it, and its command is linked into ~/.cargo/bin.
whole="$(jq -r 'if .whole then "yes" else "" end' <<<"$pin")"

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
