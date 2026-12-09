# shellcheck shell=bash
# What a build of ext-lunarlight needs from the machine, for the scripts that
# source this file: library.sh, build.sh and .github/scripts/php-ext.sh.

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
