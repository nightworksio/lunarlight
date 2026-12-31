---
section: how
---

# NativePHP and `ext-lunarlight`

**Status:** Findings for P4.3. NativePHP is not served (SPEC 1.4).
**Date:** 2026-12-04

This note answers one question from SPEC 2.3: can a NativePHP application
load `ext-lunarlight`, a Rust extension built with `ext-php-rs` and installed
with PIE from source? It answers it once for NativePHP desktop and once for
NativePHP mobile, because the two ship PHP in different ways.

## Summary

| Host | Can it load `ext-lunarlight`? | How sure |
| --- | --- | --- |
| Desktop, macOS | Yes, as a shared object named in `phpIni()` | Loading shared extensions is verified by running the binary. An `ext-php-rs` extension is not yet tried. |
| Desktop, Linux | No, with the binary NativePHP ships | Verified by running the binary. |
| Desktop, Windows | No, with the binary NativePHP ships | Stated by the static-php-cli documentation. Not run. |
| Mobile, iOS and Android | No supported way | Verified in source that there is no hook. Whether an unsupported way works is unknown. |

PHP has Lunarlight through the extension alone (SPEC 1.1), so NativePHP is
not served (SPEC 1.4). Linux and Windows desktops load no shared extension,
and a phone has no supported way to load one.

macOS could, and is not supported either: the extension would be built for each architecture
against the shipped PHP, packed into the application, signed with it and
named in `phpIni()`, with the questions under
[Open questions](#open-questions) unanswered, for one desktop system of
three.

`pie install` is never part of this on a user's machine. A NativePHP
application carries its own PHP, and the user has no compiler. An extension
in a desktop application would be a file built beforehand, once per
operating system and architecture, and packed into the application.

## How to read the evidence

Every statement below carries one of three marks.

- **Verified** means it was read in source or observed by running a binary on
  2026-12-04.
- **Documented** means the project's own documentation says so, and nothing
  here checked it.
- **Inferred** means it follows from the other two and has not been tried.

The sources, with the paths used below written relative to each repository:

- `php-bin`: `NativePHP/php-bin` 1.2.0, as Composer installed it for one
  application.
- `desktop`: `NativePHP/desktop` 2.3.0, as Composer installed it for one
  application. That application patches two files in its installed copy
  (`resources/electron/php.js` and the files under `resources/build/`), so
  neither is cited as upstream behaviour.
- `mobile-air`: `NativePHP/mobile-air`, the source of the `nativephp/mobile`
  package, at commit `a6b9f93`.
- `nativephp.com`: the documentation site's source, at commit `03db1e67`,
  and the published pages it produces.
- The PHP bundles `nativephp/mobile` downloaded for one application, release
  4.0.0 with PHP 8.5.9.

## The application this was read from

**Verified** in the application's `composer.json` and `composer.lock` files.

- Desktop: `nativephp/desktop` `^2.2`, locked at 2.3.0, with
  `nativephp/php-bin` 1.2.0. PHP `^8.5`. The driver is Electron.
- Mobile: a separate application under `mobile-app/`, with `nativephp/mobile`
  `^4.0`, locked at 4.1.0. PHP `^8.5`; `nativephp.lock` pins PHP 8.5.9 with
  ICU. Android is built for `arm64-v8a` only.
- The application sets no `NATIVEPHP_PHP_BINARY_PATH`, so its desktop build
  uses the binaries from `php-bin` as they come.

## Desktop

### Answer

On macOS, yes. The PHP binary that NativePHP ships loads a shared extension
given with `extension=`, and NativePHP has a supported place to pass that
setting. On Linux, no: the binary is fully static and refuses. On Windows,
no, according to the documentation of the tool that builds the binary.

The other route, a custom PHP binary with the extension compiled in, is
supported by NativePHP on all three systems. Whether static-php-cli can
compile a Rust extension into PHP is unknown.

### Evidence

How the binary is made and chosen.

- **Verified.** `php-bin/.github/workflows/build-php-mac.yml`,
  `build-php-linux.yml` and `build-php-win.yml` download static-php-cli
  2.8.5 and run `spc build --build-cli` with the list in
  `php-bin/php-extensions.txt`. That list is 26 extensions, all compiled in.
  There is no entry for a third-party extension and no step that builds a
  shared one.
- **Verified.** Each archive under `php-bin/bin/<os>/<arch>/php-<version>.zip`
  holds one file, `php`. There is no `phpize`, no `php-config` and no
  headers. PIE builds against `php-config`, so PIE cannot build against this
  binary directly.
- **Verified.** `desktop/src/Builder/Concerns/LocatesPhpBinary.php` reads
  `NATIVEPHP_PHP_BINARY_PATH` and falls back to `vendor/nativephp/php-bin/`.
  A project can therefore supply its own binaries, in the same
  `<os>/<arch>/php-<version>.zip` layout.
- **Documented.** The page [PHP
  Binaries](https://nativephp.com/docs/desktop/2/digging-deeper/php-binaries)
  says the same, and adds that NativePHP only ships extensions that work on
  Windows, macOS and Linux alike.

How a setting reaches PHP.

- **Verified.** `desktop/src/Contracts/ProvidesPhpIni.php` declares
  `phpIni(): array`. `desktop/src/Commands/LoadPHPConfigurationCommand.php`
  prints that array as JSON, and
  `desktop/resources/electron/electron-plugin/src/server/php.ts` turns each
  entry into a `-d key=value` argument for every PHP process it starts
  (`callPhp` and `callPhpSync`). An `extension` entry is passed like any
  other.
- **Documented.**
  [Configuration](https://nativephp.com/docs/desktop/2/getting-started/configuration)
  describes `phpIni()` under "Customize php.ini".

What the shipped binaries do. Each was taken from `php-bin` 1.2.0, PHP 8.5.6.

- **Verified, macOS arm64.** The binary reports `NTS`, PHP API `20250925`,
  and `Built by static-php-cli 2.8.5`. It links the system libraries
  dynamically (`otool -L` lists `libSystem` and five others). It exports
  1861 `zend_` and `php_` symbols, among them `zend_parse_parameters` and
  `zend_register_functions`, which an extension needs to find in its host.
- **Verified, macOS arm64.** Given `-d extension=<path>` it loaded three
  extensions that PECL had built for another PHP 8.5 on the same machine
  (`excimer`, `pcov`, `redis`). `extension_loaded()` answered `true` for
  each and `class_exists('ExcimerProfiler')` answered `true`. Those were
  built against PHP 8.5.7 and loaded into 8.5.6; the API number is what has
  to match.
- **Verified, Linux arm64.** `file` reports `statically linked` for both
  Linux binaries. Run in a container, the arm64 binary reports
  `NTS aarch64-linux-musl-gcc` and answers `extension=` with
  `Unable to load dynamic library … (Dynamic loading not supported)`.
- **Inferred, Linux x64.** It is built by the same workflow and `file`
  reports the same, so the same answer is expected. It was not run.
- **Not run, Windows.** The binary's configure line shows a static build
  without ZTS, and its import table names no `php8.dll`.
- **Documented.** The
  [static-php-cli FAQ](https://static-php.dev/en/faq/) says a purely static
  Linux build cannot load dynamic libraries; that macOS builds link system
  libraries and can load a shared extension of the same PHP version and
  thread-safety; and that on Windows the official extension files depend on
  `php8.dll`, which a static build does not have. It also describes a
  glibc-based Linux build that can load shared objects.

About the extension itself.

- **Documented.** The [ext-php-rs](https://github.com/extphprs/ext-php-rs)
  README lists Linux, macOS and Windows, and PHP 8.1 or later. An
  `ext-php-rs` extension is an ordinary shared library that PHP loads with
  `extension=`.
- **Inferred.** Nothing found makes a Rust extension different, to the
  loader, from the three C extensions that loaded on macOS. This is the part
  that has to be tried.
- **Documented.** [PIE](https://github.com/php/pie) runs `phpize` and
  configures against a `php-config`.
- **Inferred.** So `ext-lunarlight` for the desktop application is built
  against a separate PHP 8.5 that matches the shipped one (API `20250925`,
  NTS, not debug), and the resulting file is copied into the application.
  That is exactly what the three extensions above were.

### What it means for an application

- A desktop application has no Lunarlight in PHP. On Linux and Windows
  the shipped PHP cannot load the extension, and an application that
  needs one engine on a desktop needs it on all three systems.
- The extension on macOS alone would need no custom PHP binary: build it
  per architecture (`arm64`, `x64`), pack it into the application, and
  return its path from `phpIni()`. It would serve one system of three, so
  it is not offered.
- An extension on all three systems needs a custom binary through
  `NATIVEPHP_PHP_BINARY_PATH`, rebuilt for every PHP release, which
  `php-bin` rebuilds weekly. That standing cost is not paid.

### Open questions

They matter only if a desktop is ever served.

1. **Does an `ext-php-rs` extension load into the shipped macOS binary?**
   The smallest experiment: build `ext-lunarlight` (or the `ext-php-rs`
   hello-world) against any PHP 8.5 NTS on a Mac, then run the binary from
   `php-bin/bin/mac/arm64/php-8.5.zip` with
   `-n -d extension=<path> -r 'var_dump(extension_loaded("lunarlight"));'`.
   It takes one `cargo build` and no NativePHP build.
2. **Does it still load in a signed, notarised application?** The hardened
   runtime checks the signature of a library before loading it. The application
   already carries its own entitlements file and Mac App Store entitlements;
   whether the extension must be signed with the same team, or needs the
   library-validation entitlement, was not tested. The experiment is a
   signed desktop build with the file packed in, started once.
3. **How does the file get into the package, and what is its path at run
   time?** `phpIni()` needs an absolute path that is right inside the
   packaged application. No documented setting for packing an extra binary
   was found.
4. **Can static-php-cli compile a Rust extension in?** NativePHP pins
   2.8.5. The published documentation now describes version 3, which has an
   "Extending StaticPHP" section; neither was found to mention Rust. This
   matters only for Linux and Windows.
5. **Windows was not run at all.**

## Mobile

### Answer

No, not in any way NativePHP supports. On a phone PHP is a static library
linked into the application, built by NativePHP from a repository that is
not public, with a fixed list of extensions. There is no setting, no plugin
field and no build step through which an application adds a PHP extension.

Whether it could be forced, by editing the generated native project, is
unknown. It would not survive `native:install`, so it is not a basis for
the application.

### Evidence

How PHP is shipped.

- **Documented.**
  [Embedded PHP](https://nativephp.com/docs/mobile/4/architecture/embedded-php)
  says PHP is built with the embed SAPI as a library the Swift and Kotlin
  shells link against; that it is thread-safe; that the extensions are
  "statically compiled along with their dependencies", and lists them; and
  "You never build any of this yourself."
- **Verified.** `mobile-air/src/Support/PhpBinaries.php` pins a release of
  prebuilt binaries and names their source as `NativePHP/php-bin-mobile`.
  `src/Commands/InstallCommand.php`, `src/Concerns/InstallsIos.php` and
  `src/Concerns/InstallsAndroid.php` download a manifest from
  `bin.nativephp.com` and unpack one archive per platform. Nothing in them
  compiles PHP or takes a list of extensions. The only choice is with or
  without ICU.
- **Verified.** `https://github.com/NativePHP/php-bin-mobile` answers 404
  without a login. The build scripts cannot be read, so they cannot be
  extended either.
- **Verified** in the bundles downloaded for one application. The iOS archive
  holds static libraries only (`libphp.a` and its dependencies) and headers.
  The configure line recorded in `php/main/build-defs.h`, for both platforms,
  has `--enable-embed=static`, `--enable-static=yes`, `--enable-shared=no`,
  `--enable-zts` and `--enable-nativephp`. `php_config.h` defines `ZTS`. The
  extension directory is named `no-debug-zts-20250925`.
- **Verified.**
  `mobile-air/resources/androidstudio/app/src/main/cpp/CMakeLists.txt`
  links `libphp.a` whole into one shared library, `php_wrapper`, together
  with a fixed list of dependency libraries. A comment in `php_bridge.c`
  beside it says the `nativephp` extension is "statically linked via
  `--enable-nativephp`".

How a setting reaches PHP.

- **Verified.** The shell writes `php.ini` itself, with two lines for the
  CA bundle: `createPhpIni` in
  `mobile-air/resources/xcode/NativePHP/Bridge/PersistentPHPRuntime.swift`,
  and `LaravelEnvironment.kt` under
  `resources/androidstudio/app/src/main/java/com/nativephp/mobile/bridge/`.
  The embed module's `ini_entries` are fixed strings in
  `resources/xcode/Include/Bridge/PHP.c` and in `php_bridge.c`. The package
  has no counterpart of desktop's `phpIni()`.

What plugins can add.

- **Documented.** [Bridge
  Functions](https://nativephp.com/docs/mobile/4/plugins/bridge-functions) and
  the plugin pages beside it describe plugins as Swift and Kotlin classes
  called from PHP through `nativephp_call`, with native dependencies from
  Gradle, CocoaPods or Swift Package Manager. No field adds a PHP extension.

What an unsupported route would meet.

- **Verified.** The shipped `php_config.h` defines `HAVE_LIBDL` on both
  platforms, so the code path for `extension=` is compiled in.
- **Verified.** The mobile build is thread-safe (ZTS). The desktop build is
  not. One extension file can never serve both; a mobile build of
  `ext-lunarlight` would be a third and fourth target (`aarch64-apple-ios`,
  `aarch64-linux-android`), built against the headers in the bundle.
- **Inferred.** On iOS a library loaded at run time must be a signed
  framework inside the application, and the application's own executable
  would have to export PHP's symbols to it. Apple's
  [review guidelines](https://developer.apple.com/app-store/review/guidelines/)
  (2.5.2) forbid downloading code, so it could only ever be packed in.
  None of this was tried.
- **Inferred.** The other route is to build the extension as a static
  library, link it through a plugin dependency, and register its module
  from the shell's C code. The shell's C files are templates that
  `native:install` copies and replaces, and `ext-php-rs` documents only the
  shared-library form. None of this was tried.

### What it means for an application

- A mobile application has no Lunarlight in PHP through the extension, on
  iOS or on Android, and no Lunarlight work depends on the extension being
  present there.
- The mobile build pins `nativephp/mobile` and, through it, an exact PHP
  (8.5.9, thread-safe), with the extensions the bundle has. `sodium`,
  `mbstring`, `openssl` and `intl` are in the bundle's configure line; `gd`
  is disabled there and `pcntl` is absent from it.
- The supported way to reach native code on a phone is a NativePHP plugin
  whose Swift and Kotlin bridge functions call the Rust engine. It is a
  surface of its own, apart from `ext-lunarlight`, with its own vectors
  runner. The owner chose not to build one.
- The engine it calls is `lunarlight-c`, the C ABI of `bindings/c`, whose
  header `lunarlight.h` Swift imports through a module map and Kotlin
  reaches through JNI or the NDK. It carries the engines the bridge
  carries, `secret` as a handle, and `redact`'s batch call, so a plugin
  crosses once for many texts. What it answers is a buffer or a handle the
  plugin frees, and a port only PHP can answer is a task the plugin answers
  (SPEC 2.3, "C: `bindings/c`"). Its vectors run through the C ABI; a
  plugin's own runner checks only the Swift and Kotlin glue. No build of
  it for iOS or Android was tried: `cargo rustc --crate-type staticlib`
  with `--target aarch64-apple-ios` or `aarch64-linux-android` is the
  build to try, and CI builds it as a native library on Linux alone.

### Open questions

1. **Would NativePHP compile a third-party extension into its mobile
   builds, or publish the build scripts?** Only the NativePHP maintainers
   can answer. It is worth asking only if a measurement shows a need.
2. **Does the forced route work at all?** The smallest experiment is on
   Android, where one emulator build suffices: build an `ext-php-rs`
   hello-world as a static library for `aarch64-linux-android` against the
   bundle's headers, add it to `CMakeLists.txt` in the generated project,
   call `zend_startup_module` on its module entry after `php_embed_init`
   in `php_bridge.c`, and check `extension_loaded()`. A positive result
   would still be an unsupported patch to generated files.

## Related

- SPEC 1.4, and 2.3, "PHP: `bindings/php`"
- [ADR-0003](adr/0003-one-answer-in-three-languages.md): why PHP has no
  pure-PHP twin for a host that cannot load the extension
- TODO P4.3
