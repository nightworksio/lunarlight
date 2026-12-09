#!/usr/bin/env bash
# The advisories against every lockfile git tracks, each read by its own
# ecosystem's tool. A lockfile of a kind no reader here knows fails the run,
# so a new one is read without being added to a list, and none is passed over.
#
# A Cargo.lock is read twice, by cargo deny and by cargo audit's own reading
# of the lockfile, both by the deny.toml nearest above it, so one list says
# which advisories its workspace ignores for both tools. That deny.toml's
# `yanked = "deny"` is read here and nowhere else: every other check of a
# workspace's dependencies asks cargo deny for bans, licences and sources
# only, so an advisory or a yanked crate published today turns this one job
# red and hides nothing another job says. pnpm, npm and Composer read their
# own lockfiles with nothing installed.
#
# Every lockfile is read even after one has failed, and the run fails naming
# each that did. It asks the network.
#
#   advisories.sh           read every lockfile
#   advisories.sh --list    name each lockfile and its reader, reading nothing
set -euo pipefail

cd "$(dirname "$0")/../.."

# The reader of a lockfile, by its name.
reader() {
  case "$(basename "$1")" in
    Cargo.lock) echo cargo ;;
    pnpm-lock.yaml) echo pnpm ;;
    package-lock.json) echo npm ;;
    composer.lock) echo composer ;;
    *) return 1 ;;
  esac
}

# The deny.toml nearest above a directory, the repository's own at the top.
rules() {
  local directory="$1"
  until [[ -f "${directory}/deny.toml" || "$directory" == . ]]; do
    directory="$(dirname "$directory")"
  done
  echo "${directory}/deny.toml"
}

read_one() {
  local kind="$1" lockfile="$2" directory config id
  directory="$(dirname "$lockfile")"
  case "$kind" in
    cargo)
      config="$(rules "$directory")"
      # Read in a loop rather than with mapfile, which the bash macOS ships
      # lacks, and `just advisories` runs this on a developer's machine too.
      local ignored=()
      while IFS= read -r id; do
        ignored+=(--ignore "$id")
      done < <(grep -o 'RUSTSEC-[0-9]*-[0-9]*' "$config" || true)
      cargo deny --locked --manifest-path "${directory}/Cargo.toml" --config "$config" check advisories &&
        cargo audit --deny warnings ${ignored[@]+"${ignored[@]}"} --file "$lockfile"
      ;;
    pnpm) pnpm --dir "$directory" audit ;;
    npm) (cd "$directory" && npm audit --package-lock-only) ;;
    composer) composer audit --locked --working-dir "$directory" ;;
  esac
}

lockfiles=()
while IFS= read -r -d '' lockfile; do
  lockfiles+=("$lockfile")
done < <(git ls-files -z -- '*.lock' '*-lock.json' '*-lock.yaml' '*.lockb')

unknown=0
for lockfile in "${lockfiles[@]}"; do
  if ! reader "$lockfile" > /dev/null; then
    echo "::error file=${lockfile}::advisories: no reader here knows ${lockfile}; add one to .github/scripts/advisories.sh"
    unknown=1
  fi
done
[[ "$unknown" -eq 0 ]] || exit 1

if [[ "${1:-}" == --list ]]; then
  for lockfile in "${lockfiles[@]}"; do
    echo "$(reader "$lockfile") ${lockfile}"
  done
  exit 0
fi

failed=()
for lockfile in "${lockfiles[@]}"; do
  echo "::group::advisories: ${lockfile}"
  read_one "$(reader "$lockfile")" "$lockfile" || failed+=("$lockfile")
  echo "::endgroup::"
done
for lockfile in ${failed[@]+"${failed[@]}"}; do
  echo "::error file=${lockfile}::advisories: ${lockfile} names a dependency with an advisory, or one that is yanked"
done
[[ "${#failed[@]}" -eq 0 ]]
