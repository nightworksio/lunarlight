<?php

declare(strict_types=1);

namespace Lunarlight\Ical\Tests;

use Lunarlight\Ical\Limits;
use Lunarlight\Ical\Reason;
use Lunarlight\Ical\Text;
use Lunarlight\Tools\Tables;
use PHPUnit\Framework\TestCase;

/**
 * What is written in two languages is the same in both: the Rust crate's tables say what it is.
 *
 * The bounds and the kinds of recurrence, alarms and zones are passed over: PHP reaches them
 * through the extension alone, and this package, which the extension replaces, has none of them.
 * Each is named, so the lists empty as the package goes.
 */
final class TablesTest extends TestCase
{
    /** The crate's bounds this package passes over. */
    private const array PASSED_OVER_BOUNDS = [
        'MOST_DAYS_EXAMINED',
        'MOST_FIRINGS',
        'MOST_OCCURRENCES',
        'MOST_TIMES_OF_A_RULE',
    ];

    /** The crate's kinds of refusal this package passes over. */
    private const array PASSED_OVER_KINDS = ['zone'];

    public function testTheBoundsAreTheCrates(): void
    {
        self::assertSame(
            [
                'MOST_BYTES' => Limits::MOST_BYTES,
                'MOST_COMPONENTS' => Limits::MOST_COMPONENTS,
                'MOST_DEPTH' => Limits::MOST_DEPTH,
                'MOST_LINE_BYTES' => Limits::MOST_LINE_BYTES,
                'MOST_LINE_OCTETS' => Text::MOST_LINE_OCTETS,
                'MOST_PARAMS' => Limits::MOST_PARAMS,
                'MOST_PROPERTIES' => Limits::MOST_PROPERTIES,
            ],
            array_diff_key(Tables::of('ical'), array_fill_keys(['KINDS', ...self::PASSED_OVER_BOUNDS], true)),
        );
        foreach (self::PASSED_OVER_BOUNDS as $bound) {
            self::assertArrayHasKey($bound, Tables::of('ical'), 'a bound passed over is one the crate has');
        }
    }

    public function testEachReasonHasTheCratesNameAndWords(): void
    {
        $kinds = Tables::of('ical')['KINDS'] ?? null;
        self::assertIsArray($kinds);
        $kept = [];
        foreach ($kinds as $kind) {
            if (!\is_array($kind) || !\in_array($kind[0] ?? null, self::PASSED_OVER_KINDS, true)) {
                $kept[] = $kind;
            }
        }
        self::assertSame(
            $kept,
            array_map(static fn(Reason $reason): array => [$reason->value, $reason->says()], Reason::cases()),
        );
        foreach (self::PASSED_OVER_KINDS as $kind) {
            self::assertContains($kind, array_column($kinds, 0), 'a kind passed over is one the crate has');
        }
    }
}
