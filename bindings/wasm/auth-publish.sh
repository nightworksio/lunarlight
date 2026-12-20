#!/usr/bin/env bash
# Publishes @nightworksio/lunarlight-auth to GitHub Packages
# (npm.pkg.github.com, scope @nightworksio) from an auth-v<version> tag
# that auth.sh --commit made: the bytes the tag holds, nothing rebuilt.
#
#   auth-publish.sh pack <tag>
#     Takes the tag's tree as it is (git archive), checks it is the package
#     at the tag's version, that its commit has no parent, and that
#     SHA256SUMS names every other file it holds and each one's sum, then
#     packs it with npm into target/lunarlight-auth-publish/<tag>/ and
#     prints the tarball's path. Its SHA-256 and npm integrity are written
#     beside it.
#
#   auth-publish.sh publish <tarball> [--dry-run]
#     Publishes that tarball, at an exact version, to GitHub Packages: the
#     dist-tag `latest` for a release, `next` for a pre-release, so a
#     pre-release never becomes what a range picks. The token comes from
#     NODE_AUTH_TOKEN, read by npm from a config file of its own that
#     names the variable, never the value. --dry-run publishes nothing and
#     needs no token.
#
# auth-publish.yml runs the two with an attestation of the tarball between
# them; by hand, the same two commands do it. A version once published is
# never published again: the registry refuses it.
set -euo pipefail

cd "$(dirname "$0")/../.."

registry="https://npm.pkg.github.com"
name="@nightworksio/lunarlight-auth"

fail() {
  echo "auth-publish: $*" >&2
  exit 1
}

# The registry for the scope, and the token by reference: the file holds
# `${NODE_AUTH_TOKEN}`, which npm replaces as it reads it.
npmrc() {
  local file="$1" token="$2"
  printf '@nightworksio:registry=%s\n' "$registry" >"$file"
  if [[ "$token" == yes ]]; then
    # shellcheck disable=SC2016 # the variable is npm's to replace, not the shell's
    printf '//npm.pkg.github.com/:_authToken=${NODE_AUTH_TOKEN}\n' >>"$file"
  fi
}

pack() {
  local tag="${1:?usage: auth-publish.sh pack <tag>}"
  [[ "$tag" =~ ^auth-v([0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?)$ ]] || fail "\"$tag\" is no auth-v<version> tag"
  local version="${BASH_REMATCH[1]}"

  git rev-parse -q --verify "refs/tags/${tag}" >/dev/null || fail "there is no tag ${tag} here: git fetch origin refs/tags/${tag}:refs/tags/${tag}"
  [[ "$(git cat-file -t "refs/tags/${tag}")" == tag ]] || fail "${tag} is not an annotated tag, as auth.sh --commit makes"
  local commit
  commit="$(git rev-parse "refs/tags/${tag}^{commit}")"
  # The package alone, on a commit of its own, as auth.sh --commit makes it.
  [[ "$(git rev-list --parents -n 1 "$commit")" == "$commit" ]] || fail "${tag} is at ${commit}, which has a parent: it is no package auth.sh committed"

  local out="target/lunarlight-auth-publish/${tag}"
  rm -rf "$out"
  mkdir -p "$out/package"
  git archive --format=tar "$commit" | tar -x -C "$out/package"

  node - "$out/package/package.json" "$name" "$version" <<'EOF'
const [file, name, version] = process.argv.slice(2);
const manifest = JSON.parse(require('node:fs').readFileSync(file, 'utf8'));
if (manifest.name !== name) throw new Error(`the tag holds ${manifest.name}, not ${name}`);
if (manifest.version !== version) throw new Error(`the tag holds version ${manifest.version}, not ${version}`);
for (const field of ['dependencies', 'optionalDependencies', 'peerDependencies']) {
  if (manifest[field] && Object.keys(manifest[field]).length > 0) throw new Error(`the package has ${field}: it is meant to need nothing`);
}
if (manifest.scripts && Object.keys(manifest.scripts).length > 0) throw new Error('the package has scripts: nothing may run when it is installed');
EOF

  # Every file but SHA256SUMS named in it, each with its sum, and nothing
  # named that is not there.
  node - "$out/package" <<'EOF'
const { createHash } = require('node:crypto');
const { readFileSync, readdirSync, statSync } = require('node:fs');
const { join, relative, sep } = require('node:path');
const root = process.argv[2];
const walk = (dir) => readdirSync(dir).flatMap((entry) => (statSync(join(dir, entry)).isDirectory() ? walk(join(dir, entry)) : [join(dir, entry)]));
const files = walk(root).map((file) => relative(root, file).split(sep).join('/')).filter((file) => file !== 'SHA256SUMS').sort();
const sums = new Map(readFileSync(join(root, 'SHA256SUMS'), 'utf8').trim().split('\n').map((line) => {
  const match = /^([0-9a-f]{64}) {2}(.+)$/.exec(line);
  if (!match) throw new Error(`SHA256SUMS: "${line}" is no line of a sum and a file`);
  return [match[2], match[1]];
}));
const unnamed = files.filter((file) => !sums.has(file));
const missing = [...sums.keys()].filter((file) => !files.includes(file));
if (unnamed.length > 0) throw new Error(`SHA256SUMS does not name ${unnamed.join(', ')}`);
if (missing.length > 0) throw new Error(`SHA256SUMS names ${missing.join(', ')}, which the tag does not hold`);
const wrong = files.filter((file) => createHash('sha256').update(readFileSync(join(root, file))).digest('hex') !== sums.get(file));
if (wrong.length > 0) throw new Error(`the sum of ${wrong.join(', ')} is not the one SHA256SUMS names`);
console.error(`SHA256SUMS: ${files.length} files, every sum as named`);
EOF

  local packed
  packed="$(cd "$out" && npm pack ./package --ignore-scripts --json --pack-destination .)"
  local tarball integrity
  tarball="$out/$(node -e 'const [p] = JSON.parse(process.argv[1]); process.stdout.write(p.filename)' "$packed")"
  integrity="$(node -e 'const [p] = JSON.parse(process.argv[1]); process.stdout.write(p.integrity)' "$packed")"
  [[ -f "$tarball" ]] || fail "npm pack wrote no ${tarball}"
  local sha
  sha="$(node -e 'process.stdout.write(require("node:crypto").createHash("sha256").update(require("node:fs").readFileSync(process.argv[1])).digest("hex"))' "$tarball")"
  printf '%s  %s\n' "$sha" "$(basename "$tarball")" >"$tarball.sha256"
  printf '%s\n' "$integrity" >"$tarball.integrity"
  echo "packed ${name}@${version} from ${tag} (${commit}): sha256 ${sha}, integrity ${integrity}" >&2
  echo "$tarball"
}

publish() {
  local tarball="${1:?usage: auth-publish.sh publish <tarball> [--dry-run]}"
  local dry="${2:-}"
  [[ -f "$tarball" ]] || fail "there is no ${tarball}"
  [[ -z "$dry" || "$dry" == --dry-run ]] || fail "publish takes --dry-run alone after the tarball"
  local version
  # shellcheck disable=SC2016 # the template string is node's, not the shell's
  version="$(tar -xOzf "$tarball" package/package.json | node -e '
    const m = JSON.parse(require("node:fs").readFileSync(0, "utf8"));
    if (m.name !== process.argv[1]) throw new Error(`the tarball holds ${m.name}, not ${process.argv[1]}`);
    process.stdout.write(m.version);' "$name")"
  local dist_tag=latest
  [[ "$version" == *-* ]] && dist_tag=next

  local config
  config="$(mktemp)"
  trap 'rm -f "$config"' RETURN
  if [[ "$dry" == --dry-run ]]; then
    npmrc "$config" no
    npm publish "$tarball" --dry-run --ignore-scripts --userconfig "$config" --registry "$registry" --tag "$dist_tag"
    echo "would publish ${name}@${version} to ${registry} under ${dist_tag} (--dry-run: nothing was published)" >&2
  else
    [[ -n "${NODE_AUTH_TOKEN:-}" ]] || fail "NODE_AUTH_TOKEN is not set: a token that may write packages of nightworksio"
    npmrc "$config" yes
    npm publish "$tarball" --ignore-scripts --userconfig "$config" --registry "$registry" --tag "$dist_tag"
    echo "published ${name}@${version} to ${registry} under ${dist_tag}" >&2
  fi
}

case "${1:-}" in
  pack) pack "${2:-}" ;;
  publish) publish "${2:-}" "${3:-}" ;;
  *) fail "usage: auth-publish.sh pack <tag> | auth-publish.sh publish <tarball> [--dry-run]" ;;
esac
