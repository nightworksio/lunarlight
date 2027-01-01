#!/usr/bin/env bash
# Attaches files to the release of TAG that a published manifest names by
# their checksums, and holds what GitHub serves to those files.
#
# usage: attach.sh [--once] <file>...
#
# A file that is attached already is never replaced, as a package that was
# published names its checksum: it is these very bytes, or the script fails.
# With --once, for what no package names by a checksum, a file of the name
# that is there already is left though its bytes are others, as a run started
# again builds it anew and what was released first stays. It is left only
# where release.yml attested that it built it at TAG; any other was attached
# by something else, and the script fails.
# It needs TAG and GH_TOKEN, a token that may write to the release, and
# GH_REPO where the release is another repository's than the checkout's.
set -euo pipefail

tag="${TAG:?TAG names the release to attach to}"
once=""
if [[ "${1:-}" == --once ]]; then
  once=yes
  shift
fi
[[ "$#" -gt 0 ]] || {
  echo "usage: attach.sh [--once] <file>..." >&2
  exit 2
}

# The SHA-256 GitHub gives the asset of this name, or nothing.
served() {
  local asset="$1"
  gh release view "$tag" --json assets | jq -r --arg name "$asset" '.assets[] | select(.name == $name) | .digest // ""'
}

for file in "$@"; do
  name="$(basename "$file")"
  own="sha256:$(shasum -a 256 "$file" | cut -d ' ' -f 1)"
  found="$(served "$name")"
  if [[ -z "$found" ]]; then
    gh release upload "$tag" "$file"
    found="$(served "$name")"
  elif [[ -n "$once" && "$found" != "$own" ]]; then
    there="$(mktemp -d)"
    gh release download "$tag" --pattern "$name" --dir "$there"
    repository="${GITHUB_REPOSITORY:-nightworksio/lunarlight}"
    if ! gh attestation verify "${there}/${name}" --repo "$repository" \
      --signer-workflow "${repository}/.github/workflows/release.yml" --source-ref "refs/tags/${tag}" > /dev/null; then
      rm -rf "$there"
      echo "attach: ${tag} holds another ${name}, ${found}, that release.yml did not attest it built at ${tag}; where no run of this release attached it, find out who did, and delete it" >&2
      exit 1
    fi
    rm -rf "$there"
    echo "attach: ${tag} holds another ${name} already, ${found}, which release.yml built at ${tag}, so it is left"
    continue
  fi
  if [[ "$found" != "$own" ]]; then
    echo "attach: ${tag} serves ${name} as ${found:-nothing}, and the package names ${own}" >&2
    exit 1
  fi
  echo "attach: ${name} is attached to ${tag}, ${own}"
done
