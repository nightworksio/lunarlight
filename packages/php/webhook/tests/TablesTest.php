<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Tests;

use Lunarlight\Tools\Tables;
use Lunarlight\Webhook\Reason;
use Lunarlight\Webhook\Timing;
use Lunarlight\Webhook\Vendor;
use PHPUnit\Framework\TestCase;

/** What is written in two languages is the same in both: the Rust crate's tables say what it is. */
final class TablesTest extends TestCase
{
    public function testTheCatalogueHasTheSameVendors(): void
    {
        $named = Tables::of('webhook')['VENDORS'] ?? null;
        self::assertIsArray($named);
        $vendors = array_column(Vendor::cases(), 'value');
        sort($named);
        sort($vendors);

        self::assertSame($named, $vendors);
        foreach (Vendor::cases() as $vendor) {
            self::assertSame($vendor->value, $vendor->scheme()->name);
        }
    }

    /**
     * Each refusal in the order Rust declares them, saying word for word what it says, and a time
     * that is not accepted with each timing.
     */
    public function testARefusalHasTheSameKindAndSaysTheSame(): void
    {
        $all = Tables::of('webhook')['REFUSALS'] ?? null;
        self::assertIsArray($all);
        self::assertSame(array_column($all, 0), array_column(Reason::cases(), 'value'));
        foreach (Reason::cases() as $at => $reason) {
            $refusal = $all[$at] ?? null;
            self::assertIsArray($refusal);
            $said = $refusal[1] ?? null;
            self::assertIsString($said);
            if (str_contains($said, '{timing}')) {
                foreach (Timing::cases() as $timing) {
                    self::assertSame(
                        str_replace('{timing}', $timing->says(), $said),
                        $reason->message('', $timing),
                        $reason->value,
                    );
                }
                continue;
            }
            // The Rust crate's sentence holds `{what}`, or `{reason}` for what a store said.
            $what = str_contains($said, '{reason}') ? '{reason}' : '{what}';
            self::assertSame($said, $reason->message($what), $reason->value);
        }
    }

    /** Each timing in the order Rust declares them, ending the sentence as it ends it. */
    public function testATimingHasTheSameNameAndSaysTheSame(): void
    {
        $all = Tables::of('webhook')['TIMINGS'] ?? null;
        self::assertSame(
            $all,
            array_map(static fn(Timing $timing): array => [$timing->value, $timing->says()], Timing::cases()),
        );
    }
}
