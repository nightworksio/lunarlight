#!/usr/bin/env bash
# Writes the two Composer packages as the repositories Packagist reads them
# from, each with its composer.json at its root (release.yml's
# packagist-package).
#
# usage: packagist.sh <directory>
#
#   <directory>/lunarlight-php   nightworksio/lunarlight, the classes of the
#                                extension declared for an analysis and an
#                                editor, and the adapters: every file git
#                                tracks in packages/php/lunarlight
#   <directory>/ext-lunarlight   nightworksio/ext-lunarlight, the extension
#                                as PIE installs it: its composer.json and
#                                README.md, as PIE downloads the extension
#                                built from the archives on that
#                                repository's release, never from source
#
# Each holds both licences and NOTICE.md beside its manifest, and a package
# that lacks one of them is refused (licences.py).
set -euo pipefail

cd "$(dirname "$0")/../.."

out="${1:?usage: packagist.sh <directory>}"
rm -rf "${out}/lunarlight-php" "${out}/ext-lunarlight"
mkdir -p "${out}/lunarlight-php" "${out}/ext-lunarlight"

# What git tracks alone: no vendor/, and no build/ of the tests.
git archive --format=tar HEAD:packages/php/lunarlight | tar -x -C "${out}/lunarlight-php"
cp bindings/php/composer.json bindings/php/README.md "${out}/ext-lunarlight/"

for package in lunarlight-php ext-lunarlight; do
  .github/scripts/licences.py put "${out}/${package}"
  (cd "$out" && zip -q -r -X "${package}.zip" "$package")
done
.github/scripts/licences.py check "${out}/lunarlight-php.zip" "${out}/ext-lunarlight.zip"
rm "${out}/lunarlight-php.zip" "${out}/ext-lunarlight.zip"
echo "packagist: wrote ${out}/lunarlight-php and ${out}/ext-lunarlight"
