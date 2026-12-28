#!/usr/bin/env bash
# Fetches the inputs the nights' fuzzing kept for the targets named on
# stdin, one to a line, into fuzz/corpus, so a run starts from them and not
# from nothing: each night's shard uploads its corpus as the artifact
# `fuzz-corpus-<shard>`. An artifact stays for as long as it is kept, where
# a cache is dropped once the repository's caches pass their size, which the
# build caches alone do.
#
# Only the targets a run takes are unpacked, so what a night's shard uploads
# is the inputs of its own targets, and the shards' artifacts together hold
# each input once. They are hundreds of thousands of small files, and it is
# their number that an upload takes its minutes over.
#
# A target moves to another shard when one is added before it or the number
# of shards changes, so its inputs are looked for in every shard's artifact,
# those of a number past <shards> too, until one that no night has kept. Of
# each shard the newest `nights` that runs on main left are read: where the
# shard a target moved to kept nothing, its inputs are only in an older
# artifact of the shard it was in. An input is a file named for its own hash,
# so all of them merge as they are unpacked.
#
# A corpus that cannot be fetched fails nothing: the run starts from what it
# has, which the first night of all is nothing.
#
# It needs GH_TOKEN with `actions: read`, and GITHUB_REPOSITORY.
#
# usage: fuzz.sh [<options>] --list | corpus.sh <shards>
set -euo pipefail

cd "$(dirname "$0")/../.."

shards="${1:?usage: corpus.sh <shards>, the targets on stdin}"
repository="${GITHUB_REPOSITORY:?corpus: GITHUB_REPOSITORY names the repository}"
nights=2
# Only what a run of this repository on main uploaded: a pull request can
# upload an artifact of any name.
newest="[.artifacts[]
  | select(.expired | not)
  | select(.workflow_run.head_branch == \"main\")
  | select(.workflow_run.head_repository_id == .workflow_run.repository_id)][:${nights}][].id"

wanted=()
while IFS= read -r target; do
  if [[ -n "$target" ]]; then
    wanted+=("${target}/*")
  fi
done
if [[ "${#wanted[@]}" -eq 0 ]]; then
  echo "corpus: no target was named, so nothing is fetched"
  exit 0
fi

mkdir -p fuzz/corpus
scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT

# Unpacks the inputs of the targets wanted from an artifact. `unzip` ends
# with 11 where the artifact has none of one of them, which is most often so.
unpacked() {
  local archive="$1" status=0
  unzip -q -o "$archive" "${wanted[@]}" -d fuzz/corpus 2>"${scratch}/said" || status="$?"
  if [[ "$status" -ne 0 && "$status" -ne 11 ]]; then
    cat "${scratch}/said" >&2
    return 1
  fi
}

shard=0
while true; do
  if ! ids="$(gh api "repos/${repository}/actions/artifacts?name=fuzz-corpus-${shard}&per_page=30" --jq "$newest")"; then
    echo "::warning::corpus: shard ${shard}'s artifacts could not be listed, so its inputs are not fetched"
    ids=""
  elif [[ -z "$ids" && "$shard" -lt "$shards" ]]; then
    echo "corpus: no night has kept shard ${shard}'s inputs"
  fi
  if [[ -z "$ids" && "$shard" -ge "$shards" ]]; then
    break
  fi
  for id in $ids; do
    if gh api "repos/${repository}/actions/artifacts/${id}/zip" > "${scratch}/corpus.zip" \
      && unpacked "${scratch}/corpus.zip"; then
      echo "corpus: shard ${shard}'s inputs are fetched from artifact ${id}"
    else
      echo "::warning::corpus: shard ${shard}'s artifact ${id} could not be fetched"
    fi
  done
  shard=$((shard + 1))
done
echo "corpus: $(find fuzz/corpus -type f | wc -l | tr -d ' ') inputs to start from"
