#!/usr/bin/env bash
# Publishes one of the packages bundle.sh builds,
# @nightworksio/lunarlight-<bundle>, to GitHub Packages (npm.pkg.github.com,
# scope @nightworksio) from a <bundle>-v<version> tag that
# bundle.sh --commit made: the bytes the tag holds, nothing rebuilt. The
# bundle is `auth` or `web`, and a tag of one is never published as the
# other.
#
#   bundle-publish.sh <bundle> pack <tag>
#     Takes the tag's tree as it is (git archive), checks that the tag and
#     its commit are each signed by a key .github/allowed_signers of this
#     checkout names, that it is the package at the tag's version, that its
#     commit has no parent, and that
#     SHA256SUMS names every other file it holds and each one's sum, then
#     packs it with npm into target/lunarlight-<bundle>-publish/<tag>/ and
#     prints the tarball's path. Its SHA-256 and npm integrity are written
#     beside it.
#
#   bundle-publish.sh <bundle> publish <tarball> [--dry-run]
#     Publishes that tarball, at an exact version, to GitHub Packages: the
#     dist-tag `latest` for a release, `next` for a pre-release, so a
#     pre-release never becomes what a range picks. The token comes from
#     NODE_AUTH_TOKEN, read by npm from a config file of its own that
#     names the variable, never the value; the workflows hand it the
#     secret of their `publish` environment. --dry-run publishes nothing and
#     needs no token.
#
# auth-publish.yml and web-publish.yml run the two with an attestation of
# the tarball between them; by hand, the same two commands do it. A version once published is
# never published again: the registry refuses it.
set -euo pipefail

cd "$(dirname "$0")/../.."

usage="usage: bundle-publish.sh <auth|web> pack <tag> | bundle-publish.sh <auth|web> publish <tarball> [--dry-run]"
registry="https://npm.pkg.github.com"
bundle="${1:-}"

fail() {
  echo "${bundle:-bundle}-publish: $*" >&2
  exit 1
}

case "$bundle" in
  auth | web) ;;
  *)
    bundle=""
    fail "$usage"
    ;;
esac
name="@nightworksio/lunarlight-${bundle}"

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

# Whether the object `$2`, a `$1`, carries one signature and it is an SSH
# one: one line that opens a signature of any kind (a tag's stand at the
# start of a line, a commit's after `gpgsig ` or `gpgsig-sha256 `), which
# opens an SSH signature.
ssh_signed() {
  local opened
  opened="$(git cat-file "$1" "$2" | sed -E 's/^gpgsig(-sha256)? //' | grep -E '^-----BEGIN [A-Z0-9 ]*(SIGNATURE|MESSAGE)-----' || true)"
  [[ "$opened" == "-----BEGIN SSH SIGNATURE-----" ]]
}

pack() {
  local tag="${1:?$usage}"
  [[ "$tag" =~ ^${bundle}-v([0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?)$ ]] || fail "\"$tag\" is no ${bundle}-v<version> tag"
  local version="${BASH_REMATCH[1]}"

  git rev-parse -q --verify "refs/tags/${tag}" >/dev/null || fail "there is no tag ${tag} here: git fetch origin refs/tags/${tag}:refs/tags/${tag}"
  [[ "$(git cat-file -t "refs/tags/${tag}")" == tag ]] || fail "${tag} is not an annotated tag, as bundle.sh --commit makes"
  local commit
  commit="$(git rev-parse "refs/tags/${tag}^{commit}")"
  # Signed, tag and commit, by a key this checkout's list of signers names:
  # the commit has no parent, so nothing else says who made it. The list is
  # the checkout's own, which the workflows take from main, and never the
  # tag's.
  #
  # git verifies a signature with the program of the kind the signature
  # itself is, whatever gpg.format says, so an OpenPGP or X.509 one would
  # be held to whatever keyring the machine has and never to the list.
  # Each object therefore carries one signature, an SSH one, before git is
  # asked, and git is given no program that verifies another kind.
  local signers="${PWD}/.github/allowed_signers"
  [[ -f "$signers" ]] || fail "there is no .github/allowed_signers here to hold ${tag}'s signature to"
  ssh_signed tag "refs/tags/${tag}" || fail "${tag} does not carry one signature, an SSH one: tag it where tags are signed with an SSH key (tag.gpgsign, gpg.format ssh)"
  ssh_signed commit "$commit" || fail "${tag}'s commit ${commit} does not carry one signature, an SSH one: build it where commits are signed with an SSH key (commit.gpgsign, gpg.format ssh)"
  local verify=(git -c gpg.format=ssh -c "gpg.ssh.allowedSignersFile=${signers}"
    -c gpg.ssh.program=ssh-keygen -c gpg.program=false -c gpg.openpgp.program=false -c gpg.x509.program=false)
  "${verify[@]}" verify-tag "refs/tags/${tag}" >&2 || fail "${tag} is not signed by a key .github/allowed_signers names"
  "${verify[@]}" verify-commit "$commit" >&2 || fail "${tag}'s commit ${commit} is not signed by a key .github/allowed_signers names"
  # The package alone, on a commit of its own, as bundle.sh --commit makes it.
  [[ "$(git rev-list --parents -n 1 "$commit")" == "$commit" ]] || fail "${tag} is at ${commit}, which has a parent: it is no package bundle.sh committed"

  local out="target/lunarlight-${bundle}-publish/${tag}"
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

  # What its licence asks to be passed on (ADR-0004).
  local carried
  for carried in LICENSE-APACHE LICENSE-MIT NOTICE.md NOTICE-THIRD-PARTY.txt; do
    [[ -s "$out/package/$carried" ]] || fail "the package holds no ${carried}"
  done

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
  local tarball="${1:?$usage}"
  local dry="${2:-}"
  [[ -f "$tarball" ]] || fail "there is no ${tarball}"
  [[ -z "$dry" || "$dry" == --dry-run ]] || fail "publish takes --dry-run alone after the tarball"
  # npm reads "folder/name.tgz" as a repository on GitHub: the path it is given is absolute.
  tarball="$(cd "$(dirname "$tarball")" && pwd)/$(basename "$tarball")"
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

case "${2:-}" in
  pack) pack "${3:-}" ;;
  publish) publish "${3:-}" "${4:-}" ;;
  *) fail "$usage" ;;
esac
