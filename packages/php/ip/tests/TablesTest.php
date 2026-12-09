<?php

declare(strict_types=1);

namespace Lunarlight\Ip\Tests;

use Lunarlight\Ip\Address;
use Lunarlight\Ip\Range;
use Lunarlight\Ip\Reason;
use Lunarlight\Tools\Files;
use Lunarlight\Tools\Tables;
use PHPUnit\Framework\TestCase;

/** What is written in two languages is the same in both: the Rust crate's tables and data say what it is. */
final class TablesTest extends TestCase
{
    public function testTheBoundsAreTheCrates(): void
    {
        self::assertSame(
            [
                'KEY_PREFIX_V6' => Range::KEY_PREFIX_V6,
                'MOST_ADDRESS_BYTES' => Address::MOST_BYTES,
                'MOST_RANGE_BYTES' => Range::MOST_BYTES,
            ],
            array_diff_key(Tables::of('ip'), ['KINDS' => true]),
        );
    }

    public function testEachReasonHasTheCratesNameAndWords(): void
    {
        self::assertSame(
            Tables::of('ip')['KINDS'] ?? null,
            array_map(static fn(Reason $reason): array => [$reason->value, $reason->says()], Reason::cases()),
        );
    }

    public function testTheRegistriesAreTheCratesByteForByte(): void
    {
        self::assertSame(
            Files::read(Files::repository('crates/lunarlight-ip/data/special.txt')),
            Files::read(\dirname(__DIR__) . '/data/special.txt'),
        );
    }
}
