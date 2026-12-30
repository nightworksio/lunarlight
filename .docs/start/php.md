# Lunarlight in PHP

PHP has Lunarlight through one extension, `ext-lunarlight`, whose classes
are the API, under `Lunarlight\<Component>\` (`trace`'s under
`Lunarlight\Native\Trace\`). The Composer package
`nightworksio/lunarlight` declares those classes for your editor and
PHPStan, and holds the adapters for Monolog, Laravel and PSR-15.

PHP 8.4 or later, on Linux or macOS.

## Install

Nothing is published yet. Until 0.1.0, build the extension from a
clone, with every component or the ones you name, and load what it
prints:

```sh
just ext                    # every component
just ext redact,webhook     # or only these
php -d extension=<printed directory>/lunarlight.so -m
```

[bindings/php](../../bindings/php/README.md) says what the build needs,
and lists every class. The Composer package is taken by path from the
clone, `packages/php/lunarlight`, until then.

Once 0.1.0 is released, [PIE](https://github.com/php/pie) installs the
extension from the release's built archives, and Composer the package:

```sh
pie install nightworksio/ext-lunarlight
composer require nightworksio/lunarlight
```

## A first script

A redactor takes credentials out of a line, and a `Report` counts what
it took:

<!-- from: bindings/php/tests/RedactAnswersTest.php -->

```php
$report = new Report();
$redactor = new Redactor(new Rules(marker: '<gone>', known: ['DOOR' => self::KNOWN]));

self::assertSame('say <gone> twice: <gone>', $redactor->text('say opensesame twice: opensesame', $report));
```

A `Secret` writes its name, never its value, wherever it is printed:

<!-- from: bindings/php/tests/SecretClassesTest.php -->

```php
$secret = Secret::named('API_TOKEN', self::VALUE);
self::assertSame('API_TOKEN', $secret->name);
self::assertSame(self::VALUE, $secret->expose());
self::assertSame('[REDACTED:API_TOKEN]', $secret->redacted());
self::assertSame('[REDACTED:API_TOKEN]', (string) $secret);
self::assertSame('"[REDACTED:API_TOKEN]"', json_encode($secret));
```

## Every log redacted

`RedactingProcessor` redacts each record of a Monolog logger: its
message, its context and what other processors added.

<!-- from: packages/php/lunarlight/tests/Redact/LoggingTest.php -->

```php
$handler = new TestHandler();
$logger = new Logger('app', [$handler], [new RedactingProcessor()]);
$logger->pushProcessor(static function (LogRecord $record): LogRecord {
    $record->extra['url'] = 'https://h/?token=abc';

    return $record;
});
$logger->error('password=hunter2', ['token' => ['a'], 'user' => 7]);

$record = $handler->getRecords()[0];
self::assertSame('password=[REDACTED]', $record->message);
self::assertSame(['token' => '[REDACTED]', 'user' => 7], $record->context);
self::assertSame(['url' => 'https://h/?token=[REDACTED]'], $record->extra);
```

In Laravel, register `RedactServiceProvider`, which taps every log
channel with the `Redactor` the application binds. It is not
discovered, so requiring the package changes no log on its own.

## What the extension carries

Each [component page](../components/README.md) shows its PHP beside its
Rust. The extension carries these:

- secrets and keys: `secret`, `redact`, `crypto`, `token`, `webhook`;
- formats: `json`, `yaml`, `toml`, `csv`, `cbor`, `ical`, `jsonld`,
  `cloudevents`, `codeowners`, `statement`, `ident`;
- the network: `http`, `egress`, `socket`, `ip`, `sse`, `crawl`, `webpush`,
  `activitypub`, `gateway`, `mail`, `oauth`;
- text and languages: `locale`, `messageformat`, `named`, `shown`, `prose`;
- time and quantities: `clock`, `schedule`, `units`, `backoff`;
- an application and its build: `problem`, `trace`, `doctor`, `config`,
  `ci`, `codegen`, `cassette`, `merge`, `glob`.

- [packages/php/lunarlight](../../packages/php/lunarlight/README.md): the
  stubs, the adapters and PHPStan.
- [nativephp.md](../nativephp.md): which NativePHP hosts can load the
  extension.
- [websockets-in-php.md](../guides/websockets-in-php.md): a WebSocket
  opened from PHP through the egress policy.
