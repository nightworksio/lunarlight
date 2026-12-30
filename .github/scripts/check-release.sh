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
#   check-release.sh presets <dir>      the presets of the tools it runs,
#                                       packed into <dir> as the npm package
#                                       lunarlight-check-presets-<tag>.tgz and
#                                       the Composer package
#                                       lunarlight-check-presets-<tag>.zip,
#                                       with both licences and NOTICE.md in
#                                       each and its SHA-256 beside it; from
#                                       0.1.0, and under any version where
#                                       DRY_RUN is set
#   check-release.sh publish <dir>      the release of TAG made with every
#                                       archive, package and checksum in <dir>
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

what="${1:?usage: check-release.sh <build <target>|presets <directory>|publish <directory>>}"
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
  presets)
    directory="${2:?name the directory the packages are written to}"
    if [[ -z "${DRY_RUN:-}" && "$version" == 0.0.* ]]; then
      echo "check-release: the presets are packed from 0.1.0, and lunarlight-check is at ${version}"
      exit 0
    fi
    presets=crates/lunarlight-check/presets
    for manifest in package.json composer.json; do
      said="$(jq -r .version "${presets}/${manifest}")"
      if [[ "$said" != "$version" ]]; then
        echo "check-release: ${presets}/${manifest} says ${said}, and lunarlight-check is at ${version}" >&2
        exit 1
      fi
    done
    mkdir -p "$directory"
    directory="$(cd "$directory" && pwd)"
    stage="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/lunarlight-check-presets"
    rm -rf "$stage"
    mkdir -p "${stage}/npm" "${stage}/composer"
    files=(README.md gitleaks.toml nextest.toml renovate.json)
    for kind in npm composer; do
      for file in "${files[@]}"; do
        cp "${presets}/${file}" "${stage}/${kind}/"
      done
      .github/scripts/licences.py put "${stage}/${kind}"
    done
    cp "${presets}/package.json" "${stage}/npm/"
    cp "${presets}/composer.json" "${stage}/composer/"
    name="lunarlight-check-presets-${tag}"
    packed="$(cd "${stage}/npm" && npm pack --silent --pack-destination "$directory")"
    mv "${directory}/${packed}" "${directory}/${name}.tgz"
    # The files at the archive's top, as Composer unpacks a package's, in
    # one order and each of one time, so the same commit packs the same
    # bytes.
    find "${stage}/composer" -type f -exec touch -t 198001010000 {} +
    (cd "${stage}/composer" && find . -type f | LC_ALL=C sort | zip -q -X -D "${directory}/${name}.zip" -@)
    for package in "${name}.tgz" "${name}.zip"; do
      .github/scripts/licences.py check "${directory}/${package}"
      (cd "$directory" && shasum -a 256 "$package" > "${package}.sha256")
      echo "check-release: ${directory}/${package}"
    done
    if [[ -n "${GITHUB_OUTPUT:-}" ]]; then
      echo "packages=${directory}/${name}" >> "$GITHUB_OUTPUT"
    fi
    ;;
  publish)
    directory="${2:?name the directory of the archives}"
    files=()
    while IFS= read -r -d '' file; do
      files+=("$file")
    done < <(find "$directory" -type f \( -name 'lunarlight-check-*.tar.gz' -o -name 'lunarlight-check-*.tar.gz.sha256' \
      -o -name 'lunarlight-check-presets-*.tgz' -o -name 'lunarlight-check-presets-*.tgz.sha256' \
      -o -name 'lunarlight-check-presets-*.zip' -o -name 'lunarlight-check-presets-*.zip.sha256' \) -print0 | sort -z)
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
      --notes "lunarlight-check ${version}, the kit's baseline as one command, and the presets of the tools it runs as an npm and a Composer package. Each file's SHA-256 is beside it; a wrapper pins the archive it downloads." \
      "${files[@]}"
    ;;
  *)
    echo "check-release: there is nothing called ${what}; name build, presets or publish" >&2
    exit 2
    ;;
esac
