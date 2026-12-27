#!/usr/bin/env bash
# The links of every file lychee reads, asked of their hosts, by lychee.toml.
# A host that leaves a runner without an answer says nothing of the change,
# so those lychee.toml names as slow are left to the second pass alone, where
# a timeout passes and a link that is wrong, a 404 or a 410, still fails.
# Both passes run whatever the first one says.
#
# With --since, the links are judged by the change since a commit, as a pull
# request's and a push's are: a link to a file of the repository is looked at
# wherever it is, since only a change to the repository breaks one, and of
# the links to a host those alone the commit's tree holds in no file. A link
# that dies fails nobody's change so. The nightly run has no commit to hold
# a change against and asks every link, as this does where the commit is
# empty or none of this history, or its tree has no lychee.toml. Each tree
# is read by its own lychee.toml, so a link the change takes off the list of
# those left out counts as one it adds.
#
#   links.sh                    ask every link
#   links.sh --since <commit>   ask those the change since the commit adds
#
# It needs lychee and the network. It reads the repository it is in, or the
# one LINKS_ROOT names. A run that finds no link at all has read nothing,
# and fails.
set -euo pipefail

cd "${LINKS_ROOT:-$(dirname "$0")/../..}"

base=""
case "${1:-}" in
  "") ;;
  --since) base="${2-}" ;;
  *)
    echo "usage: links.sh [--since <commit>]" >&2
    exit 2
    ;;
esac

scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT

# Runs lychee, and names each link it found wrong as an error of the run,
# which is what the ci-red issue quotes.
asked() {
  local status=0
  "$@" > "${scratch}/said" || status=$?
  cat "${scratch}/said"
  if [[ "$status" -ne 0 ]]; then
    grep -E '^\[[A-Z0-9]+\] ' "${scratch}/said" | sed 's/^/::error::links: /' || true
    echo "::error::links: lychee ended with ${status}"
  fi
  return "$status"
}

# Every link of `input`, a directory or a file, in the two passes.
passes() {
  local input="$1" failed=0
  asked \
    lychee --no-progress --config lychee.toml "$input" || failed=1
  asked \
    lychee --no-progress --config lychee.toml --accept-timeouts --exclude '.' --include '^https://firstdonoharm\.dev/' "$input" || failed=1
  return "$failed"
}

# The links to a host either pass would ask of `input`, from the directory
# this is run in, each once.
hosts() {
  local input="$1"
  lychee --quiet --dump --config lychee.toml "$input" > "${scratch}/dump"
  lychee --quiet --dump --config lychee.toml --exclude '.' --include '^https://firstdonoharm\.dev/' "$input" >> "${scratch}/dump"
  sed -n '/^https\{0,1\}:/p' "${scratch}/dump" | LC_ALL=C sort -u
}

hosts . > "${scratch}/here"
if [[ ! -s "${scratch}/here" ]]; then
  echo "::error::links: lychee found no link to a host in any file, so nothing was checked"
  exit 1
fi

if [[ -n "$base" ]] && ! git cat-file -e "${base}:lychee.toml" 2>/dev/null; then
  echo "links: ${base} is no commit of this history with a lychee.toml, so every link is asked"
  base=""
fi
if [[ -z "$base" ]]; then
  echo "links: every link is asked, $(wc -l < "${scratch}/here" | tr -d ' ') of them to a host"
  passes .
  exit
fi

# The commit's tree by an index of its own: `git archive` leaves out what
# .gitattributes keeps from an export.
GIT_INDEX_FILE="${scratch}/index" git read-tree "$base"
GIT_INDEX_FILE="${scratch}/index" git checkout-index --all --prefix="${scratch}/base/"
(cd "${scratch}/base" && hosts .) > "${scratch}/there"
LC_ALL=C comm -23 "${scratch}/here" "${scratch}/there" > "${scratch}/added"

failed=0
asked \
  lychee --no-progress --config lychee.toml --offline . || failed=1
if [[ ! -s "${scratch}/added" ]]; then
  echo "links: the change since ${base} adds no link to a host"
  exit "$failed"
fi
echo "links: the change since ${base} adds these links, which are asked:"
sed 's/^/  /' "${scratch}/added"
# Each as the target of an HTML link, which lychee reads whole whatever is
# in it, where a bare one in a text ends at the punctuation after it.
sed 's/&/\&amp;/g; s/"/\&quot;/g; s/</\&lt;/g; s/>/\&gt;/g; s/.*/<a href="&">link<\/a>/' "${scratch}/added" > "${scratch}/added.html"
if ! diff <(hosts "${scratch}/added.html") "${scratch}/added"; then
  echo "::error::links: lychee does not read back the links the change adds, so they were not all checked"
  exit 1
fi
passes "${scratch}/added.html" || failed=1
exit "$failed"
