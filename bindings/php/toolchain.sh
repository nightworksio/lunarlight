# shellcheck shell=bash
# What a build of ext-lunarlight needs from the machine, for the scripts that
# source this file: library.sh, build.sh, glibc.sh, oldest.sh, sanitized.sh
# and .github/scripts/php-ext.sh.

# The oldest glibc a release's archives for Linux load on, manylinux2014's,
# as the Python wheels' is (python-wheel.sh): that of RHEL 7, older than that
# of any distribution that is still maintained.
# shellcheck disable=SC2034 # read by the scripts that source this file
OLDEST_GLIBC=2.17

# Fails, saying why, where php-config is not on the PATH: the extension
# builds against the PHP it names.
needs_php_config() {
  if ! command -v php-config > /dev/null; then
    echo "php: php-config is not on the PATH; install PHP 8.4 or later with its development files" >&2
    exit 1
  fi
}

# On macOS, points the build script of ext-php-rs at Xcode's libclang, which
# it finds through DYLD_FALLBACK_LIBRARY_PATH, where that is not set already.
finds_libclang() {
  if [[ "$(uname)" == Darwin && -z "${DYLD_FALLBACK_LIBRARY_PATH:-}" ]]; then
    DYLD_FALLBACK_LIBRARY_PATH="$(xcode-select -p)/Toolchains/XcodeDefault.xctoolchain/usr/lib"
    export DYLD_FALLBACK_LIBRARY_PATH
  fi
}

# Fetches php.net's source of the PHP `minor` into `into`, where it is not
# there, and prints where it is. Each is pinned by its SHA-256 as php.net says
# it, and one of other bytes is refused.
php_source() {
  local minor="$1" into="$2" php sha256 source
  case "$minor" in
    8.4) php=8.4.29 sha256=f9b561a9990affaf48d0bec376a6b8c15c3324db0eac178b2a90a31bd285db47 ;;
    8.5) php=8.5.14 sha256=1aa2b57cb65747377cb76c54c21780b6fb5b1906af431f8e2812e5ab3435e17e ;;
    *)
      echo "php: no source of PHP ${minor} is pinned here" >&2
      return 1
      ;;
  esac
  source="${into}/php-${php}.tar.xz"
  if [[ ! -f "$source" ]]; then
    curl -sSfL --proto '=https' --tlsv1.2 --retry 3 --retry-delay 2 --retry-all-errors -o "$source" \
      "https://www.php.net/distributions/php-${php}.tar.xz" || return 1
  fi
  if [[ "$(shasum -a 256 "$source" | cut -d ' ' -f 1)" != "$sha256" ]]; then
    echo "php: the source of PHP ${php} is not the one pinned" >&2
    return 1
  fi
  echo "$source"
}
