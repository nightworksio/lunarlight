#!/usr/bin/env bash
# Fetches the inputs the nights' fuzzing kept, into fuzz/corpus, so a run
# starts from them and not from nothing: each night's shard uploads its
# corpus as the artifact `fuzz-corpus-<shard>`, and this takes the newest of
# each shard that a run on main left. An artifact stays for as long as it
# is kept, where a cache is dropped once the repository's caches pass their
# size, which the build caches alone do.
#
# Every shard's is fetched, by a night's shard too: a target moves to
# another shard when one is added before it. An input is a file named for
# its own hash, so the shards' corpora merge as they are unpacked.
#
# A corpus that cannot be fetched fails nothing: the run starts from what it
# has, which the first night of all is nothing.
#
# It needs GH_TOKEN with `actions: read`, and GITHUB_REPOSITORY.
#
# usage: corpus.sh <shards>
set -euo pipefail

cd "$(dirname "$0")/../.."

shards="${1:?usage: corpus.sh <shards>}"
repository="${GITHUB_REPOSITORY:?corpus: GITHUB_REPOSITORY names the repository}"
# Only what a run of this repository on main uploaded: a pull request can
# upload an artifact of any name.
newest='[.artifacts[]
  | select(.expired | not)
  | select(.workflow_run.head_branch == "main")
  | select(.workflow_run.head_repository_id == .workflow_run.repository_id)][0].id // empty'

mkdir -p fuzz/corpus
scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT
for ((shard = 0; shard < shards; shard++)); do
  if ! id="$(gh api "repos/${repository}/actions/artifacts?name=fuzz-corpus-${shard}&per_page=30" --jq "$newest")"; then
    echo "::warning::corpus: shard ${shard}'s artifacts could not be listed, so its inputs are not fetched"
    continue
  fi
  if [[ -z "$id" ]]; then
    echo "corpus: no night has kept shard ${shard}'s inputs"
    continue
  fi
  if gh api "repos/${repository}/actions/artifacts/${id}/zip" > "${scratch}/${shard}.zip" \
    && unzip -q -o "${scratch}/${shard}.zip" -d fuzz/corpus; then
    echo "corpus: shard ${shard}'s inputs are fetched from artifact ${id}"
  else
    echo "::warning::corpus: shard ${shard}'s artifact ${id} could not be fetched"
  fi
done
echo "corpus: $(find fuzz/corpus -type f | wc -l | tr -d ' ') inputs to start from"
