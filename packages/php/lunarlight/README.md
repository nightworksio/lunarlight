# nightworksio/lunarlight

The classes of `ext-lunarlight`, the PHP extension that carries Lunarlight's
engines, declared for an analysis and for an editor, and the adapters that
hand them to a framework. PHP has Lunarlight through the extension alone:
this package holds no engine, and requires the extension at its own
version, so the classes it declares are the ones PHP loads.

```sh
pie install nightworksio/ext-lunarlight
composer require nightworksio/lunarlight
```

## What it declares

`stubs/` holds a file for each component the extension carries,
`<component>.stub.php`, such as `secret.stub.php`.
[What the extension carries](../../../.docs/start/php.md#what-the-extension-carries)
lists them.

A component too large for one file, or with a part a build may leave out,
has a file for each of its parts, `<component>-<part>.stub.php`, such as
`http-cookies` or `redact-learned`. The head of each file names the build
that registers its classes where one does: `crypto`'s parts where it
carries `crypto-rustcrypto`, `webhook-sign` where it carries
`webhook-sign`.

Each declares the classes the extension registers for that component under
`Lunarlight\<Component>\`.

A plain value an object holds is a `readonly` property, which the extension
serves by a getter. What may hold a credential is behind a method, and
every parameter that may carry one is a `SensitiveParameter`. The
extension's README lists each class.

Besides what each stub says a method throws, any call may throw an `Error`
saying `the library broke off where it panicked`, where the extension
panicked, which it never does on purpose; it quotes nothing the panic
said.

Everything that reads the time, a check of a delivery, of the token it
carries or of an ID token, and a breaker or a bucket, is told it by a
clock: the extension's own, `Lunarlight\Clock\Clock`, or one of PSR-20,
`Psr\Clock\ClockInterface`, and PHP's own where none is given.

Both answer `now()` with a `DateTimeImmutable`, so a framework's clock is
handed over as it is and a test stops time with
`Lunarlight\Clock\StoppedClock`. The package requires `psr/clock`, which
declares PSR-20's, so an analysis knows the type.

The stubs are never loaded, and nothing autoloads them: the extension
defines these classes, and declaring one again is an error. A build of the
extension that leaves a component out registers none of its classes, while
its stub still declares them.

The extension's suite holds every stub to what the extension registers:
each class, what it extends and implements, an enum's cases, its constants,
its public properties, and each method's parameters, which may be left out
and which are a `SensitiveParameter`. A stub's type may be narrower than
the extension's, never wider.

A class the extension registers and no stub declares fails the suite, and
so does a stub that declares a class of another component.

## Adapters

A class of the extension cannot implement an interface that only a
framework declares, so what does is PHP, here, over the extension's
classes. Each framework is a suggestion of the package, and an adapter is
loaded only where its class is named.

- `Lunarlight\Redact\Monolog\RedactingProcessor` removes credentials from
  every record of a Monolog logger, its message, its context and what other
  processors added, by the `Redactor` it is given.
- `Lunarlight\Redact\Laravel\RedactServiceProvider` redacts every log
  channel of a Laravel application, by the `Redactor` the application binds,
  through `Lunarlight\Redact\Laravel\RedactsLogs`, a channel's `tap`. It is
  not discovered, so requiring the package changes no log.
- `Lunarlight\Webhook\Psr\VerifyWebhook`, a PSR-15 middleware, lets a
  delivery through once its `Verifier` has verified it, with its `Verified`
  as the request's attribute of that name, and answers every other request
  the same empty 401.

`VerifyWebhook` is told what to do with a delivery that comes again, and is
not made without:

```php
use Lunarlight\Webhook\Psr\Replays;
use Lunarlight\Webhook\Psr\VerifyWebhook;
use Lunarlight\Webhook\Vendor;
use Lunarlight\Webhook\Verifier;

$verifier = new Verifier(Vendor::GitHub, $secret);
$webhook = new VerifyWebhook($verifier, $responses, $streams, Replays::refused($seen));
```

- `Replays::refused($seen)` remembers each delivery in your store, a
  `Lunarlight\Webhook\Seen`, for a week or the seconds you give, and refuses
  it the second time. Where the handler throws or answers a 5xx, the delivery
  is forgotten, so its sender's next attempt is handled.
- `Replays::accepted()` has each handled as often as it comes. It is for a
  vendor that presents a token and signs nothing, whose deliveries cannot be
  told apart, and for a handler that does no harm twice.
- A body past `mostBodyBytes`, 1 MiB where you give none, is answered `413`
  and not read whole.

The adapters' tests run with the extension loaded and the frameworks the
package's `composer.lock` names.

## PHPStan

`extension.neon` has PHPStan read the stubs, so an analysis that runs
without the extension loaded knows its classes. With
[phpstan/extension-installer](https://github.com/phpstan/extension-installer)
it is included on its own; without it, a project includes it:

```neon
includes:
    - vendor/nightworksio/lunarlight/extension.neon
```

## Versions

The package's version is the extension's, and it requires
`ext-lunarlight` at exactly that version: the stubs of one release describe
that release's classes. `lunarlight-arch` holds the requirement to the
version of the release, as it holds every version written by hand.
