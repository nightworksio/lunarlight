#!/usr/bin/env bash
# The two halves of .github/actions/rust-cache that are not an action's.
#
#   rust-cache.sh plan    the paths and the key of KIND's cache, from TARGET,
#                         BIN and HASH: as step outputs, and in the job's
#                         environment for rust-cache-save
#   rust-cache.sh hit     whether the restore found the exact key (HIT), in
#                         the job's environment for rust-cache-save
#   rust-cache.sh prune   the workspace's own crates out of RUST_CACHE_TARGET:
#                         what a change builds again anyway, and what would
#                         otherwise pile up with every commit saved. With
#                         them go what cargo lays beside a profile's
#                         dependencies from those crates, their libraries,
#                         programs, modules and examples, and what a script
#                         wrote from them at the top of the directory
set -euo pipefail

case "${1:-}" in
  plan)
    paths="${HOME}/.cargo/registry/index
${HOME}/.cargo/registry/cache
${HOME}/.cargo/git/db"
    if [[ -n "${TARGET:-}" ]]; then
      paths+=$'\n'"${TARGET}"
    fi
    if [[ "${BIN:-false}" == true ]]; then
      paths+=$'\n'"${HOME}/.cargo/bin/wasm-bindgen*"
    fi
    key="${KIND:?}-${HASH:?}"
    for file in "${GITHUB_OUTPUT:?}" "${GITHUB_ENV:?}"; do
      name=paths key_name=key
      [[ "$file" == "$GITHUB_ENV" ]] && name=RUST_CACHE_PATHS key_name=RUST_CACHE_KEY
      {
        echo "${name}<<PATHS"
        echo "$paths"
        echo PATHS
        echo "${key_name}=${key}"
      } >> "$file"
    done
    echo "RUST_CACHE_TARGET=${TARGET:-}" >> "$GITHUB_ENV"
    ;;
  hit)
    if [[ "${HIT:-}" == true ]]; then
      echo "RUST_CACHE_HIT=true" >> "${GITHUB_ENV:?}"
    else
      echo "RUST_CACHE_HIT=false" >> "${GITHUB_ENV:?}"
    fi
    ;;
  prune)
    target="${RUST_CACHE_TARGET:-}"
    [[ -n "$target" && -d "$target" ]] || exit 0
    # A profile is target/<profile>, or target/<triple>/<profile>.
    for profile in "$target"/*/ "$target"/*/*/; do
      rm -rf "${profile}incremental" "${profile}examples" "${profile}"*lunarlight* \
        "${profile}"deps/*lunarlight* "${profile}".fingerprint/*lunarlight* "${profile}"build/*lunarlight*
    done
    rm -rf "$target"/*lunarlight*
    du -sh "$target"
    ;;
  *)
    echo "usage: rust-cache.sh plan|hit|prune" >&2
    exit 2
    ;;
esac
