<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Gateway\Slack;
use Lunarlight\MessageFormat\Formatter;
use Lunarlight\Redact\Redactor;
use Lunarlight\Secret\Secret;
use Lunarlight\Trace\Endpoint;
use Lunarlight\Trace\Tracer;
use PHPUnit\Framework\TestCase;

/**
 * Objects of the extension that an application keeps in a static property until PHP ends, which
 * frees them after the extension is told the request is over. `ended.php` lets go of what PHPUnit
 * keeps and leaves these, so that the sanitizer tells of what is read after it is freed, or is
 * never freed, as PHP frees them (sanitized.sh).
 */
final class KeptToTheEndTest extends TestCase
{
    /** @var list<object> each left to PHP's end */
    private static array $kept = [];

    public function testAnObjectIsKeptUntilPhpEnds(): void
    {
        self::$kept = [
            new Tracer('notes', Endpoint::json(new Secret('https://traces.out-there/v1/traces')), new Redactor()),
            new Formatter('en', null, ['own' => static fn(): string => 'x']),
            new Slack\Session(Secret::of('slack-app-token'), new Slack\Settings()),
        ];

        self::assertCount(3, self::$kept);
    }
}
