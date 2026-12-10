<?php

declare(strict_types=1);

namespace Lunarlight\Cbor\Tests;

use Lunarlight\Cbor\Limits;
use Lunarlight\Cbor\Reason;
use Lunarlight\Tools\Tables;
use PHPUnit\Framework\TestCase;

/** What is written in two languages is the same in both: the Rust crate's tables say what it is. */
final class TablesTest extends TestCase
{
    public function testTheLimitsAreTheCrates(): void
    {
        $limits = new Limits();
        self::assertSame(
            Tables::of('cbor')['LIMITS'] ?? null,
            ['bytes' => $limits->mostBytes(), 'depth' => $limits->mostDepth(), 'items' => $limits->mostItems()],
        );
    }

    public function testEachReasonHasTheCratesNameAndWords(): void
    {
        self::assertSame(
            Tables::of('cbor')['KINDS'] ?? null,
            array_map(static fn(Reason $reason): array => [$reason->value, $reason->says()], Reason::cases()),
        );
    }
}
