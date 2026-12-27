#!/usr/bin/env bash
# Builds lunarlight-check, the kit's baseline as one command, with the kit's
# manifest of pins and scripts packed inside it, and publishes it under its
# own tag, check-v<version>, the version every crate of the workspace is at.
#
#   check-release.sh build <target>     the command built for <target>, packed
#                                       as lunarlight-check-<tag>-<target>.tar.gz
#                                       with both licences and NOTICE.md beside
#                                       it, and its SHA-256 in <archive>.sha256,
#                                       which a wrapper pins
#   check-release.sh publish <dir>      the release of TAG made with every
#                                       archive and checksum in <dir>
#
# It needs TAG, the tag released, which must be check-v<version>, and for
# publish GH_TOKEN, a token that may make the release. The release is never
# the repository's latest, which is the components' own. With DRY_RUN=1, a
# build packs under any TAG, and publish says what it would release.
#
# A release made by a workflow's own token starts no workflow, so release.yml,
# which builds what the components' releases attach, never runs for it, and
# each of its jobs passes over a check-v release made by hand.
set -euo pipefail

cd "$(dirname "$0")/../.."

what="${1:?usage: check-release.sh <build <target>|publish <directory>>}"
tag="${TAG:?TAG names the tag released}"

version="$(cargo metadata --no-deps --format-version 1 |
  jq -r '.packages[] | select(.name == "lunarlight-check") | .version')"
if [[ -z "${DRY_RUN:-}" && "$tag" != "check-v${version}" ]]; then
  echo "check-release: ${tag} is not check-v${version}, the version lunarlight-check is at" >&2
  exit 1
fi

case "$what" in
  build)
    target="${2:?name the target built for}"
    out="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/lunarlight-check-release"
    rm -rf "$out"
    mkdir -p "${out}/lunarlight-check"
    rustup target add "$target"
    cargo build --release --locked -p lunarlight-check --target "$target"
    cp "target/${target}/release/lunarlight-check" "${out}/lunarlight-check/"
    .github/scripts/licences.py put "${out}/lunarlight-check"
    .github/scripts/third_party.py crates/lunarlight-check/Cargo.toml "$target" \
      > "${out}/lunarlight-check/NOTICE-THIRD-PARTY.txt"
    archive="${out}/lunarlight-check-${tag}-${target}.tar.gz"
    tar -czf "$archive" -C "$out" lunarlight-check
    .github/scripts/licences.py check "$archive"
    # The checksum names the archive alone, so `sha256sum --check` reads it
    # beside the archive wherever both are downloaded to.
    (cd "$out" && shasum -a 256 "$(basename "$archive")" > "$(basename "$archive").sha256")
    if [[ -n "${GITHUB_OUTPUT:-}" ]]; then
      echo "archive=${archive}" >> "$GITHUB_OUTPUT"
    fi
    echo "check-release: ${archive}"
    ;;
  publish)
    directory="${2:?name the directory of the archives}"
    files=()
    while IFS= read -r -d '' file; do
      files+=("$file")
    done < <(find "$directory" -type f \( -name 'lunarlight-check-*.tar.gz' -o -name 'lunarlight-check-*.tar.gz.sha256' \) -print0 | sort -z)
    if [[ "${#files[@]}" -eq 0 ]]; then
      echo "check-release: ${directory} holds no archive to release" >&2
      exit 1
    fi
    if [[ -n "${DRY_RUN:-}" ]]; then
      echo "check-release: would release ${tag} with:"
      printf '  %s\n' "${files[@]}"
      exit 0
    fi
    gh release create "$tag" --verify-tag --latest=false \
      --title "lunarlight-check ${version}" \
      --notes "lunarlight-check ${version}, the kit's baseline as one command. Each archive's SHA-256 is beside it; a wrapper pins the one it downloads." \
      "${files[@]}"
    ;;
  *)
    echo "check-release: there is nothing called ${what}; name build or publish" >&2
    exit 2
    ;;
esac
