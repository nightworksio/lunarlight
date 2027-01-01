#!/usr/bin/env bash
# The advisories against every lockfile git tracks, each read by its own
# ecosystem's tool. A lockfile of a kind no reader here knows fails the run,
# so a new one is read without being added to a list, and none is passed over.
# The components' vectors are data, and a vector may be named as a lockfile
# is, so nothing under vectors/ is one.
#
# A Cargo.lock is read twice, by cargo deny and by cargo audit's own reading
# of the lockfile, both by the deny.toml nearest above it, so one list says
# which advisories its workspace ignores for both tools. That deny.toml's
# `yanked = "deny"` is read here and nowhere else: every other check of a
# workspace's dependencies asks cargo deny for bans, licences and sources
# only, so an advisory or a yanked crate published today turns this one job
# red and hides nothing another job says. pnpm, npm, Composer and uv read
# their own lockfiles with nothing installed. Go and Gradle have no such
# command, so osv-scanner reads a go.mod, which names the version of every
# module a build takes and of Go itself, and what Gradle is held to: a
# gradle.lockfile, or the verification-metadata.xml that names each file
# a build may fetch.
#
# Every lockfile is read even after one has failed, and the run fails naming
# each that did, as shipped or as tooling. Both fail it, and they are told
# apart so an advisory in what a user installs is seen first: tooling is a
# lockfile of the fuzz targets, of a test's probe, of CI's own tools under
# .github, of the extension's tests, or of a
# project in examples/ci that kit.yml holds the kit to. A shipped pnpm or
# Composer lockfile is read twice, for the packages' own dependencies, which
# are shipped, and for their development tools. Composer reads what is
# required alone (--no-dev) or everything, so its second reading names a
# shipped dependency's advisory again, as tooling. A tooling one is read
# once, for everything it names, since all of it is tooling. It asks the
# network, and a reading that fails and names no advisory is asked again, up
# to ADVISORIES_TRIES times in all (1 by default), ADVISORIES_PAUSE seconds
# apart (10).
#
# With --since, the advisories are judged by the change since a commit, as a
# pull request's and a push's are: one the change brings fails, and one that
# was there already is told as a warning and in the step's summary, and
# fails nothing, since an advisory published today is no fault of the change
# it is read beside. A reading that fails is of what was there already where
# nothing it reads changed since the commit, or where the same reading of
# the commit's own tree names every advisory it does. A reading that names
# none it can tell apart fails where what it reads changed. A run without
# --since, the nightly one and a release's, fails for all of them. Where
# the commit is empty, or no commit of this history, all of them are read
# so too.
#
#   advisories.sh                    read every lockfile
#   advisories.sh --since <commit>   the same, and fail for what the change
#                                    since the commit brings alone
#   advisories.sh --list             name each lockfile, its reader and what
#                                    it is for, reading nothing
#
# It reads the repository it is in, or the one ADVISORIES_ROOT names, as the
# kit's supply-chain tier names the project it checks. A Cargo.lock with no
# deny.toml above it is read by each tool's own defaults.
set -euo pipefail

cd "${ADVISORIES_ROOT:-$(dirname "$0")/../..}"

# The reader of a lockfile, by its name.
reader() {
  case "$(basename "$1")" in
    Cargo.lock) echo cargo ;;
    pnpm-lock.yaml) echo pnpm ;;
    package-lock.json) echo npm ;;
    composer.lock) echo composer ;;
    uv.lock) echo uv ;;
    go.mod | gradle.lockfile | verification-metadata.xml) echo osv ;;
    *) return 1 ;;
  esac
}

# Whether a lockfile's dependencies are shipped or tooling, as said above.
purpose() {
  case "$1" in
    fuzz/* | .github/* | bindings/php/tests/* | packages/ts/*/test/* | examples/ci/*) echo tooling ;;
    *) echo shipped ;;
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

# The files whose change can change what a reading of a lockfile finds: the
# lockfile, and those that say which advisories its reader passes over.
read_from() {
  local kind="$1" directory
  directory="$(dirname "$2")"
  echo "$2"
  case "$kind" in
    cargo)
      while [[ "$directory" != . ]]; do
        echo "${directory}/deny.toml"
        directory="$(dirname "$directory")"
      done
      echo deny.toml
      ;;
    pnpm) printf '%s\n' "${directory}/package.json" "${directory}/pnpm-workspace.yaml" "${directory}/.npmrc" ;;
    npm) printf '%s\n' "${directory}/package.json" "${directory}/.npmrc" ;;
    composer) echo "${directory}/composer.json" ;;
    uv) printf '%s\n' "${directory}/pyproject.toml" "${directory}/uv.toml" ;;
    osv) echo "${directory}/osv-scanner.toml" ;;
    *) ;;
  esac
}

# What the output of a reading on stdin names, one to a line, sorted: the id
# of each advisory, under every name its reader gives it, and each yanked
# crate with its version, by cargo audit's word for it. What cargo deny says
# of an advisory its configuration ignores and nothing has is no finding.
findings() {
  sed $'s/\x1b\\[[0-9;]*m//g' | awk '
    /^warning\[advisory-not-detected\]/ { passed = 1 }
    /^[[:space:]]*$/ { passed = 0 }
    passed { next }
    /^Crate:/ { crate = $2 }
    /^Version:/ { version = $2 }
    /^Warning:[[:space:]]*yanked/ { print "yanked " crate "@" version; next }
    {
      line = $0
      while (match(line, /(RUSTSEC|PYSEC|CVE|MAL|GO)-[0-9]+-[0-9]+|(GHSA|PKSA)(-[0-9a-z][0-9a-z][0-9a-z][0-9a-z])+/)) {
        print substr(line, RSTART, RLENGTH)
        line = substr(line, RSTART + RLENGTH)
      }
    }' | sort -u
}

read_one() {
  local kind="$1" lockfile="$2" directory config id bad=0
  directory="$(dirname "$lockfile")"
  case "$kind" in
    cargo)
      config="$(rules "$directory")"
      # Read in a loop rather than with mapfile, which the bash macOS ships
      # lacks, and `just advisories` runs this on a developer's machine too.
      local ignored=() given=()
      if [[ -f "$config" ]]; then
        given=(--config "$config")
        while IFS= read -r id; do
          ignored+=(--ignore "$id")
        done < <(grep -o 'RUSTSEC-[0-9]*-[0-9]*' "$config" || true)
      fi
      cargo deny --locked --manifest-path "${directory}/Cargo.toml" ${given[@]+"${given[@]}"} check advisories || bad=1
      cargo audit --deny warnings ${ignored[@]+"${ignored[@]}"} --file "$lockfile" || bad=1
      return "$bad"
      ;;
    pnpm)
      # pnpm reads every dependency where it is told neither part.
      local part=()
      [[ "${3:-prod}" == all ]] || part=("--${3:-prod}")
      pnpm --dir "$directory" audit ${part[@]+"${part[@]}"}
      ;;
    npm) (cd "$directory" && npm audit --package-lock-only) ;;
    composer)
      local only=()
      [[ "${3:-prod}" == prod ]] && only=(--no-dev)
      composer audit --locked ${only[@]+"${only[@]}"} --working-dir "$directory"
      ;;
    uv) (cd "$directory" && uv audit --locked) ;;
    # Whether the code calls what is at fault is not asked, as that builds it.
    osv) osv-scanner scan source --no-call-analysis=go --lockfile "$lockfile" ;;
    *)
      echo "advisories: no reading is written for ${kind}" >&2
      return 1
      ;;
  esac
}

lockfiles=()
while IFS= read -r -d '' lockfile; do
  lockfiles+=("$lockfile")
done < <(git ls-files -z -- '*.lock' '*-lock.json' '*-lock.yaml' '*.lockb' '*.lockfile' ':(glob)**/go.mod' \
  ':(glob)**/gradle/verification-metadata.xml' ':(exclude)vectors/')

unknown=0
for lockfile in "${lockfiles[@]}"; do
  if ! reader "$lockfile" > /dev/null; then
    echo "::error file=${lockfile}::advisories: no reader here knows ${lockfile}; add one to .github/scripts/advisories.sh"
    unknown=1
  fi
done
[[ "$unknown" -eq 0 ]] || exit 1

case "${1:-}" in
  "" | --list) ;;
  --since) [[ "$#" -eq 2 ]] || { echo "usage: advisories.sh --since <commit>" >&2; exit 2; } ;;
  *) echo "usage: advisories.sh [--list | --since <commit>]" >&2; exit 2 ;;
esac
if [[ "${1:-}" == --list ]]; then
  for lockfile in "${lockfiles[@]}"; do
    echo "$(reader "$lockfile") ${lockfile} $(purpose "$lockfile")"
  done
  exit 0
fi

# Each reading: a lockfile, what it is for, and for pnpm and Composer which
# dependencies: a shipped lockfile's are told apart, and a tooling one's
# are read whole.
readings=()
for lockfile in "${lockfiles[@]}"; do
  kind="$(reader "$lockfile")"
  if [[ ("$kind" == pnpm || "$kind" == composer) && "$(purpose "$lockfile")" == shipped ]]; then
    readings+=("${lockfile} shipped prod" "${lockfile} tooling dev")
  else
    readings+=("${lockfile} $(purpose "$lockfile") all")
  fi
done

scratch="$(mktemp -d)"
since=""
before="${scratch}/before"
ended() {
  [[ ! -d "$before" ]] || git worktree remove --force "$before"
  rm -rf "$scratch"
}
trap ended EXIT
if [[ "${1:-}" == --since ]]; then
  if [[ -n "$2" ]] && git rev-parse --verify --quiet --end-of-options "${2}^{commit}" > "${scratch}/since"; then
    since="$(<"${scratch}/since")"
    echo "advisories: one that ${since} has already is told, and one the change since brings fails"
  else
    echo "advisories: ${2:-no commit} is nothing to hold the change against, so every advisory fails"
  fi
fi

# One reading in this directory, its output kept in a file, asked again
# where it failed and names nothing, as it does where a registry did not
# answer.
asked() {
  local out="$1" try=1
  shift
  until read_one "$@" > "$out" 2>&1; do
    [[ "$try" -lt "${ADVISORIES_TRIES:-1}" && -z "$(findings < "$out")" ]] || return 1
    try=$((try + 1))
    sleep "${ADVISORIES_PAUSE:-10}"
  done
}

# Whether the change since the commit brings what a failed reading found.
# What it brings, or what was there, is left in `named`.
brought() {
  local kind="$1" lockfile="$2" share="$3" file files=() prefix
  named="$(findings < "${scratch}/now" | paste -sd ' ' -)"
  while IFS= read -r file; do
    files+=("$file")
  done < <(read_from "$kind" "$lockfile")
  ! git diff --quiet "$since" -- "${files[@]}" || return 1
  prefix="$(git rev-parse --show-prefix)"
  git cat-file -e "${since}:${prefix}${lockfile}" 2>/dev/null || return 0
  [[ -d "$before" ]] || git worktree add --quiet --detach "$before" "$since"
  if (cd "${before}/${prefix}" && asked "${scratch}/then" "$kind" "$lockfile" "$share"); then
    return 0
  fi
  [[ -n "$named" ]] || return 0
  file="$(comm -23 <(findings < "${scratch}/now") <(findings < "${scratch}/then") | paste -sd ' ' -)"
  [[ -n "$file" ]] || return 1
  named="$file"
}

failed=() told=()
for reading in "${readings[@]}"; do
  read -r lockfile kind part <<<"$reading"
  echo "::group::advisories: ${lockfile} (${kind})"
  passed=yes
  asked "${scratch}/now" "$(reader "$lockfile")" "$lockfile" "$part" || passed=no
  cat "${scratch}/now"
  echo "::endgroup::"
  [[ "$passed" == no ]] || continue
  if [[ -z "$since" ]]; then
    failed+=("$reading")
  elif brought "$(reader "$lockfile")" "$lockfile" "$part"; then
    echo "advisories: the change brings ${named:-what the reading above fails for} to ${lockfile}"
    failed+=("$reading")
  else
    told+=("| \`${lockfile}\` | ${kind} | ${named:-the reading failed and named none} |")
    echo "::warning file=${lockfile}::advisories (${kind}): ${lockfile} had this before the change, which does not fail for it: ${named:-the reading failed and named none}"
  fi
done
if [[ "${#told[@]}" -gt 0 && -n "${GITHUB_STEP_SUMMARY:-}" ]]; then
  {
    echo "### Advisories there before the change"
    echo
    echo "They fail the nightly run and hold a release, and not this change."
    echo
    echo "| lockfile | of what is | advisories |"
    echo "| --- | --- | --- |"
    printf '%s\n' "${told[@]}"
    echo
  } >> "$GITHUB_STEP_SUMMARY"
fi
for kind in shipped tooling; do
  for reading in ${failed[@]+"${failed[@]}"}; do
    read -r lockfile of _ <<<"$reading"
    [[ "$of" == "$kind" ]] || continue
    echo "::error file=${lockfile}::advisories (${kind}): ${lockfile} names a dependency with an advisory, or one that is yanked"
  done
done
[[ "${#failed[@]}" -eq 0 ]]
