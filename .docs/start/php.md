# Lunarlight in PHP

PHP has Lunarlight through one extension, `ext-lunarlight`, whose classes
are the API, under `Lunarlight\<Component>\`. The Composer package
`nightworksio/lunarlight` declares those classes for your editor and
PHPStan, and holds the adapters for Monolog, Laravel and PSR-15.

PHP 8.4 or 8.5, on Linux with glibc or on macOS with Apple silicon. The archives of a release are for PHP 8.4
and 8.5, on Linux with glibc 2.17 or later, on x86_64 and arm64, and on macOS
on arm64.

## Install

[PIE](https://github.com/php/pie) installs the extension, and Composer the
package:

```sh
pie install nightworksio/ext-lunarlight
composer require nightworksio/lunarlight
```

PIE takes an archive a release built, and builds nothing itself. So it fails
on Alpine, on a Mac with an Intel processor, on Windows and on another PHP
than these two. [Stability](../stability.md#phps-archives) has the whole
matrix.

On another Linux or Mac, build the extension from a clone, with every
component or the ones you name, and load what it prints:

```sh
just ext                    # every component
just ext redact,webhook     # or only these
php -d extension=<printed directory>/lunarlight.so -m
```

[bindings/php](../../bindings/php/README.md) says what the build needs,
and lists every class.

## A first script

It needs the extension alone. A `Secret` writes its name wherever it is
printed, and a `Redactor` takes a value it knows out of any text:

<!-- from: packages/php/lunarlight/examples/redact.php -->

```php
<?php

declare(strict_types=1);

use Lunarlight\Redact\Redactor;
use Lunarlight\Redact\Rules;
use Lunarlight\Secret\Secret;

// Written anywhere, a secret shows its name. Only expose() gives its value.
$password = Secret::named('DATABASE_PASSWORD', 'hunter2');
echo "connecting with {$password}", PHP_EOL;

// A text that holds the value all the same is cleaned before it is written.
$redactor = new Redactor(new Rules(
    known: ['DATABASE_PASSWORD' => $password->expose()],
    namedKnown: true,
));
echo $redactor->text('login failed for hunter2'), PHP_EOL;
```

It prints:

```text
connecting with [REDACTED:DATABASE_PASSWORD]
login failed for [REDACTED:DATABASE_PASSWORD]
```

## Every log redacted

`RedactingProcessor` redacts each record of a Monolog logger: its message,
its context and what other processors added. Monolog is a package of its own:

```sh
composer require monolog/monolog
```

<!-- from: packages/php/lunarlight/examples/log.php -->

```php
<?php

declare(strict_types=1);

use Lunarlight\Redact\Monolog\RedactingProcessor;
use Monolog\Handler\StreamHandler;
use Monolog\Logger;

require __DIR__ . '/../vendor/autoload.php';

$logger = new Logger('app', [new StreamHandler('php://output')], [new RedactingProcessor()]);

$logger->error('password=hunter2', ['token' => 'abc', 'user' => 7]);
```

The line reads `app.ERROR: password=[REDACTED] {"token":"[REDACTED]","user":7} []`,
after its time.

In Laravel, register `RedactServiceProvider`, which taps every log
channel with the `Redactor` the application binds. It is not
discovered, so requiring the package changes no log on its own.

## What the extension carries

Each [component page](../components/README.md) shows its PHP beside its
Rust. The extension carries these:

- secrets and keys: `secret`, `redact`, `crypto`, `token`,
  `openid`, `webhook`;
- formats: `json`, `yaml`, `toml`, `csv`, `cbor`, `ical`, `jsonld`,
  `cloudevents`, `codeowners`, `statement`, `ident`;
- the network: `http`, `egress`, `socket`, `ip`, `sse`, `crawl`, `webpush`,
  `activitypub`, `gateway`, `mail`, `oauth`;
- text and languages: `locale`, `messageformat`, `named`, `shown`, `prose`;
- time and quantities: `clock`, `schedule`, `units`, `backoff`;
- an application and its build: `problem`, `trace`, `doctor`, `config`,
  `ci`, `codegen`, `cassette`, `merge`, `glob`.

## Where next

- [packages/php/lunarlight](../../packages/php/lunarlight/README.md): the
  stubs, the adapters and PHPStan.
- [nativephp.md](../nativephp.md): which NativePHP hosts can load the
  extension.
- [websockets-in-php.md](../guides/websockets-in-php.md): a WebSocket
  opened from PHP through the egress policy.
