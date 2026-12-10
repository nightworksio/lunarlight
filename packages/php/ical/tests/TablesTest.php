<?php

declare(strict_types=1);

namespace Lunarlight\Ical\Tests;

use Lunarlight\Ical\Limits;
use Lunarlight\Ical\Reason;
use Lunarlight\Ical\Text;
use Lunarlight\Tools\Tables;
use PHPUnit\Framework\TestCase;

/** What is written in two languages is the same in both: the Rust crate's tables say what it is. */
final class TablesTest extends TestCase
{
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
            array_diff_key(Tables::of('ical'), ['KINDS' => true]),
        );
    }

    public function testEachReasonHasTheCratesNameAndWords(): void
    {
        self::assertSame(
            Tables::of('ical')['KINDS'] ?? null,
            array_map(static fn(Reason $reason): array => [$reason->value, $reason->says()], Reason::cases()),
        );
    }
}
