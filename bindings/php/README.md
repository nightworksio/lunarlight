# ext-lunarlight

The engines of Lunarlight as one PHP extension, built from Rust with
[ext-php-rs](https://github.com/davidcole1340/ext-php-rs). PHP loads it as
`lunarlight`. It only makes the Composer packages faster: each package answers
on its own, and hands its work to the extension where the extension carries
its component at the package's own version (SPEC 2.3).

It is glue over `lunarlight-bridge`, the surface of JSON and bytes every
binding is a layer over: each class turns PHP's values into what the bridge
reads, and what it answers into PHP's, and names no engine. Where an engine
asks something only PHP can answer, an application's functions as a
message is written or the store a delivery is accepted once by, the bridge
asks it through its question loop, and the extension puts each question
to the callable or the object it was handed.

## What it carries

Each component is a Cargo feature of its own name, all five by default, and
each layer is one that turns on the components of that layer it carries:
`values` is `locale`, and `engines` the other four. Its
classes are under `Lunarlight\Native\<Component>\`, and it registers its
version as `LUNARLIGHT_<COMPONENT>_VERSION`, which
`Lunarlight\Bytes\Extension::answers()` compares with the version of the
packages.

| Component | Native classes | Composer package |
|-----------|----------------|------------------|
| `redact` | `Keys`, `Shape`, `Redactor`, `Stream`, `Report`, `Gate`, `Alike`, `Spelling` | `nightworksio/lunarlight-redact` |
| `webhook` | `Key`, `Sent`, `Scheme`, `Verifier`, `Verified`, `OpenId`, `Jwks`, `IdTokenRules`, `Screened`, `IdToken` | `nightworksio/lunarlight-webhook` |
| `locale` | `Tag`, `Range`, `Languages`, `AcceptLanguage`, `Spelling` | `nightworksio/lunarlight-locale` |
| `statement` | `Format`, `Options`, `Reader`, `Statement`, `Unreadable` | `nightworksio/lunarlight-statement` |
| `messageformat` | `Message`, `Formatter`, `Formatted`, `Number`, `PluralRules`, `PluralForms`, `Unreadable`, `Unevaluable` | `nightworksio/lunarlight-messageformat` |

Where a component has a package, its native classes take and give what the
package's classes of the same names do. The enums and exceptions are the
package's own, made by the package's own constructors and factories, so a
refusal has the same class, message and code whichever code made it, and the
package is loaded beside the extension. Where a method of the package lives
on an enum, as `Spelling::read` and `Vendor::scheme` do, the native class has
a static method that takes the case, or its value, first.

The classes of `statement` and `messageformat` take and give nothing of a
package: they follow the crate's API in the style of the other packages, and
`nightworksio/lunarlight-statement` and `nightworksio/lunarlight-messageformat`
hold them inside their own classes. What the engine answers in a
struct is an array with the names of its fields, and their exceptions are
classes of the extension's own with public properties: `kind`, and for a
message that cannot be read its `errors`. A statement that does not add up is
no exception: `Statement::check()` answers `['unbalanced' => ['difference' =>
…]]` beside its other verdicts, as the crate and the TypeScript package do. A `Formatter` takes an application's functions as one callable,
given the function's name and what it is called with, which answers `null`
for a function it does not have, the name of an error, or what the function
resolved to; a number is a `Number`, so that `1.0` stays `1.0`.

`lunarlight.stub.php` declares the classes the packages hand their work to, for
their analysis and for an editor, and `tests/StubTest.php` holds each method it
declares to the one the extension registers.

## Nothing can be printed

No object of the extension has a property but the ones the package shows,
none can be serialised, and every parameter that may carry a credential is a
`SensitiveParameter`, so no trace shows it. `tests/SecretsTest.php` prints
every class that holds one with `var_dump`, `print_r`, `var_export`,
`debug_zval_dump`, `json_encode` and `serialize`, and reads the traces of
the refusals it is handed one in.

## Building and installing

It is a Cargo workspace of its own, which depends on the bridge by its
path, so that no command of the main workspace needs what it does: PHP 8.4
or later with `php-config`, and libclang, from which ext-php-rs generates its
bindings to PHP. Its `deny.toml` is the main workspace's, but for the second
versions and the licences that ext-php-rs's build brings, and
`lunarlight-arch` holds it, and the crate's dependencies, to the main
workspace's rules. On macOS the build script finds Xcode's libclang through
`DYLD_FALLBACK_LIBRARY_PATH`:

```sh
export DYLD_FALLBACK_LIBRARY_PATH="$(xcode-select -p)/Toolchains/XcodeDefault.xctoolchain/usr/lib"
cargo build --release --manifest-path bindings/php/Cargo.toml
php -d extension="$PWD/bindings/php/target/release/liblunarlight.dylib" -m   # .so on Linux
```

`build.sh <features>` builds it for release with those features alone and
prints the directory it copied `lunarlight.so` to, under
`target/ext-lunarlight/`: `just ext redact,webhook` or `just ext engines` is
a variant, and `just ext` the default, every component, which is what a
release attaches.

ext-php-rs is used without its default features: `runtime` loads libclang
through `libloading`, which `deny.toml` refuses, so the build links it.

`composer.json` describes the extension to [PIE](https://github.com/php/pie).
It is installed from a release's built archives (`pre-packaged-binary`),
named `php_lunarlight-<version>_php<8.4|8.5>-<arm64|x86_64>-<darwin|linux>-<glibc|musl|bsdlibc>[-zts].zip`,
since PIE builds from source with `phpize` alone. A thread-safe (ZTS) PHP on
Linux takes the archive named with `-zts`, built against one; macOS's
archives are for a PHP that is not thread-safe, and Windows is not built.

## Tests

`just php-ext` runs the workspace's gates through
`.github/scripts/php-ext.sh`: formatting, clippy, `cargo deny` over bans,
licences and sources, and the suite, `cargo test`; its advisories are
`.github/scripts/advisories.sh`'s, which reads every lockfile. The suite is
PHP's, and its Rust tests, `tests/suite.rs`, run it with the library cargo
built for the test, the default build a release carries: so `cargo llvm-cov`
measures what the PHP tests run of the extension, and `cargo mutants` asks
them to catch each mutant of it. The PHP tests of the group `slow`, which
take minutes where the rest take a moment, are a Rust test of their own,
which a run for each mutant leaves out: a quick test holds what they hold.
Each runs `vectors.sh` with that library, which checks that PHP loads it
and that every component it carries registers the main workspace's version,
which each component's manifest takes. It then runs the tests under `tests/`
with the extension loaded, on the tools the PHP packages share in
`packages/php/tools`: the vectors of every component it carries, answered by
its native classes as the crates' own runners answer them, and the tests
above. Webhook's package passes over the ID tokens and the cases that name
which time is not accepted, a critical header or an unfit key, which its own
code does not tell apart; the extension answers every one. Redact's runner
passes over `learned/`, which the extension has no class for.

`library.sh` builds the library the packages' tests load, and `vectors.sh`
where it is run by itself, and prints where it is.
Where `LUNARLIGHT_PHP_EXTENSION` names one already built, it builds nothing.
`library.sh --without <component>` builds the guard build of every other
component the extension carries.

The `guard` feature is for tests alone, and `library.sh` builds with it. It
counts every call into a class under `Lunarlight\`, which
`Lunarlight\Native\Guard::calls()` answers by `Class::method`, and lets the
setting `lunarlight.guard_version`, given with `-d`, stand in for every
component's version. `packages/php/tools/run.sh <package> guard` holds a
package's hand-off with them: it runs the package's vectors without the
extension, with it, and with one that says it is of another version, and
fails a run in which a vector was answered by another engine than the run is
for. With the extension every vector reaches the component's native classes
and none the package's own engine; in the other two none reaches the
extension. A fourth run loads the variant `library.sh --without` builds for
the package's component, in which none may reach it either: the package
sees that its component is not built in.
