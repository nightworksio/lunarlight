#!/usr/bin/env bash
# Whether the release of TAG publishes to a registry, and at which version.
#
# usage: publishes.sh <crates|npm|packagist|pypi|go|swift|maven>
#
# It writes `publish=yes` and `version=<X.Y.Z>`, or a release candidate's
# `version=<X.Y.Z-rc.N>`, to GITHUB_OUTPUT, from what
# the registry's packages say their version is. Every package moves at one
# version (SPEC 1.5), which lunarlight-arch's versions rule holds, so one
# file stands for a registry's packages. Nothing is published before
# 0.1.0, as no crate is: packages of 0.0 write `publish=` alone, whatever the
# tag, since a pre-release's tag is no version of theirs. From then on a tag
# that is not v<version> fails, and so does a Go module of a second major
# version whose path does not end in it, as Go asks.
set -euo pipefail

cd "$(dirname "$0")/../.."

registry="${1:?usage: publishes.sh <crates|npm|packagist|pypi|go|swift|maven>}"
tag="${TAG:?TAG names the release}"
case "$registry" in
  go) said=packages/go/version.go version="$(sed -n 's/^const Version = "\(.*\)"$/\1/p' packages/go/version.go)" ;;
  swift)
    said=packages/swift/Lunarlight/Version.swift
    version="$(sed -n 's/^public let version = "\(.*\)"$/\1/p' "$said")"
    ;;
  # What every crate inherits, and what packages/jvm/build.gradle reads.
  crates | maven) said=Cargo.toml version="$(sed -n '/^\[workspace\.package\]$/,/^\[/s/^version = "\(.*\)"$/\1/p' Cargo.toml)" ;;
  npm)
    said=packages/ts/secret/package.json
    version="$(sed -n 's/^  "version": "\(.*\)",$/\1/p' "$said")"
    ;;
  # The extension's own workspace, which the archives PIE installs are built from.
  packagist)
    said=bindings/php/Cargo.toml
    version="$(sed -n '/^\[workspace\.package\]$/,/^\[/s/^version = "\(.*\)"$/\1/p' "$said")"
    ;;
  pypi)
    said=bindings/python/pyproject.toml
    version="$(sed -n '/^\[project\]$/,/^\[/s/^version = "\(.*\)"$/\1/p' "$said")"
    ;;
  *)
    echo "publishes: ${registry} is no registry; name crates, npm, packagist, pypi, go, swift or maven" >&2
    exit 2
    ;;
esac

if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-rc\.[1-9][0-9]*)?$ ]]; then
  echo "publishes: ${said} says no version X.Y.Z or X.Y.Z-rc.N, but '${version}'" >&2
  exit 1
fi
if [[ "$version" == 0.0.* ]]; then
  echo "publishes: ${said} says ${version}, and nothing is published before 0.1.0"
  echo "publish=" >> "$GITHUB_OUTPUT"
  exit 0
fi
if [[ "$tag" != "v${version}" ]]; then
  echo "publishes: the release is ${tag}, and ${said} says ${version}" >&2
  exit 1
fi
if [[ "$registry" == go ]]; then
  major="${version%%.*}"
  module="$(awk '$1 == "module" { print $2 }' packages/go/go.mod)"
  if [[ "$major" -ge 2 && "$module" != */v"${major}" ]]; then
    echo "publishes: v${version} is published as ${module}/v${major}, which go.mod does not say" >&2
    exit 1
  fi
fi
echo "publishes: ${registry} takes ${version}"
printf 'publish=yes\nversion=%s\n' "$version" >> "$GITHUB_OUTPUT"
