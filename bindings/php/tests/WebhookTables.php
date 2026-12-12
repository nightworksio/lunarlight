<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use PHPUnit\Framework\Assert;

/**
 * What the webhook crate says of each refusal and each time, read from its `tables.json`: the
 * words of the engine, which no test copies from its source.
 *
 * @phpstan-type Said array{string, string} a name, and what the engine says of it
 */
trait WebhookTables
{
    /** @return array{VENDORS: list<string>, REFUSALS: list<Said>, TIMINGS: list<Said>} */
    private static function tables(): array
    {
        $tables = json_decode(
            (string) file_get_contents(\dirname(__DIR__, 3) . '/crates/lunarlight-webhook/tables.json'),
            true,
            flags: JSON_THROW_ON_ERROR,
        );
        Assert::assertIsArray($tables);

        /** @var array{VENDORS: list<string>, REFUSALS: list<Said>, TIMINGS: list<Said>} */
        return $tables;
    }

    /** What the engine says of the time `$timing`. */
    private static function says(string $timing): string
    {
        return array_column(self::tables()['TIMINGS'], 1, 0)[$timing];
    }

    /** @return iterable<string, array{string, string}> each refusal, by its kind, and what it says */
    public static function refusals(): iterable
    {
        foreach (self::tables()['REFUSALS'] as [$kind, $message]) {
            yield $kind => [$kind, $message];
        }
    }

    /** What the refusal `$message` says about `x-signature`, of a time not valid yet. */
    private static function said(string $message): string
    {
        return strtr($message, [
            '{what}' => 'x-signature',
            '{reason}' => 'x-signature',
            '{timing}' => self::says('not_yet'),
        ]);
    }
}
