#!/usr/bin/env bash
# An engine change brings its vectors (AGENTS.md, rule 4). Compares the tree
# with a base commit, and fails when an engine's src/ differs and its
# vectors/<component>/ does not. A TypeScript package's own src/,
# packages/ts/<component>/src/, is held as its crate's is: where the package
# is the engine, as a pure TypeScript twin is, its change alters an answer
# just as the crate's does.
#
# A component of another layer that has vectors is held the same way: its
# answers are shared across languages as an engine's are, whichever layer it
# is in. An engine with no vectors is held all the same, so its first answer
# comes with a vector. A test module below src/ is no source of an answer, so
# a change to one alone asks for no vector.
#
# A change that cannot alter an answer says so in a commit message since the
# base, with a line `Vectors: unchanged (<component>[, <component>...]),
# <why>`, which waives the components it names and no other. A line of
# another form, such as one that names none, waives nothing and is reported.
# A waiver is the author's word, so where WAIVED names a file, each crate
# that passed by its waiver alone is written to it, a line each, and the
# vectors tier tests that crate's mutants of the change against its vectors
# alone (vectors-waived.sh), which shows a waiver over code no vector reads.
#
#   vectors-touched.sh <base commit>
#   vectors-touched.sh --waivers < messages   # the components messages waive
#   vectors-touched.sh --answering < paths    # the paths that can change an answer
#   vectors-touched.sh --cases < paths        # the components whose cases they change
set -euo pipefail

# The components the commit messages on stdin waive, one to a line; each
# `Vectors:` line of another form is reported, and waives nothing.
waivers() {
  local line form='^Vectors: unchanged \(([a-z0-9-]+(, [a-z0-9-]+)*)\), .+'
  while IFS= read -r line; do
    [[ "$line" == Vectors:* ]] || continue
    if [[ "$line" =~ $form ]]; then
      printf '%s\n' "${BASH_REMATCH[1]//, /$'\n'}"
    else
      echo "vectors-touched: \"${line}\" waives nothing: a waiver names what it covers, as \`Vectors: unchanged (<component>[, <component>...]), <why>\`" >&2
    fi
  done
}

# The paths on stdin that can change an answer: those below a crate's src/
# or a TypeScript package's, but not a test module there, a `tests.rs`, a
# `.test.ts` or a file in a `tests/` directory, which no answer is read
# from.
answering() {
  grep -E '^(crates|packages/ts)/[^/]+/src/' | grep -vE '/tests\.rs$|\.test\.ts$|/tests/' || true
}
# The components whose cases the paths on stdin change, one to a line: a
# case is a JSON file below vectors/<component>/. A README or a note beside
# the cases is prose about them, and changes no answer they hold, so it does
# not stand in for a vector.
cases() {
  sed -n 's|^vectors/\([^/]*\)/.*\.json$|\1|p' | sort -u
}
if [[ "${1:-}" == --cases ]]; then
  cases
  exit
fi
if [[ "${1:-}" == --waivers ]]; then
  waivers
  exit
fi
if [[ "${1:-}" == --answering ]]; then
  answering
  exit
fi

base="${1:?usage: vectors-touched.sh <base commit>}"
cd "$(dirname "$0")/../.."

# The engines as `lunarlight-arch engines` lists them, which an architecture
# test holds vectors/ENGINES to, so this reads them without a build.
engines="$(cat vectors/ENGINES)"
if [[ -z "$engines" ]]; then
  echo "vectors-touched: vectors/ENGINES names no engine, so nothing would be checked" >&2
  exit 1
fi

# Every component that holds a vector, beside the engines.
held="$engines"
for directory in vectors/*/; do
  [[ -d "$directory" ]] || continue
  crate="lunarlight-$(basename "$directory")"
  [[ -n "$(find "$directory" -type f -name '*.json' -print -quit)" ]] || continue
  grep -qx "$crate" <<<"$held" || held+=$'\n'"$crate"
done

# Uncommitted and untracked changes count, so the check can be run before
# the commit as well as on a pull request.
changed="$(git diff --name-only "$base" --; git ls-files --others --exclude-standard)"
waived="$(git log --format=%B "${base}..HEAD" | waivers)"
answers="$(answering <<<"$changed")"
touched="$(cases <<<"$changed")"

if [[ -n "${WAIVED:-}" ]]; then
  : >"$WAIVED"
fi
missing=0
while IFS= read -r crate; do
  component="${crate#lunarlight-}"
  sources=()
  grep -q "^crates/${crate}/src/" <<<"$answers" && sources+=("crates/${crate}/src")
  grep -q "^packages/ts/${component}/src/" <<<"$answers" && sources+=("packages/ts/${component}/src")
  [[ "${#sources[@]}" -gt 0 ]] || continue
  grep -qxF "$component" <<<"$touched" && continue
  if grep -qx "$component" <<<"$waived"; then
    echo "vectors-touched: ${sources[*]} changed without vectors/${component}/, which a commit says leaves them unchanged"
    if [[ -n "${WAIVED:-}" && "${sources[0]}" == crates/* ]]; then
      echo "$crate" >>"$WAIVED"
    fi
    continue
  fi
  echo "vectors-touched: ${sources[*]} changed since ${base} and vectors/${component}/ did not; add or update a vector, or say \`Vectors: unchanged (${component}), <why>\` in a commit message" >&2
  missing=1
done <<<"$held"
exit "$missing"
