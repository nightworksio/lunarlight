<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Tests;

use Lunarlight\Tools\Tables;
use Lunarlight\Webhook\Reason;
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

    /** Each refusal in the order Rust declares them, saying word for word what it says. */
    public function testARefusalHasTheSameKindAndSaysTheSame(): void
    {
        $refusals = Tables::of('webhook')['REFUSALS'] ?? null;
        self::assertIsArray($refusals);
        self::assertSame(array_column($refusals, 0), array_column(Reason::cases(), 'value'));
        foreach (Reason::cases() as $at => $reason) {
            $refusal = $refusals[$at] ?? null;
            self::assertIsArray($refusal);
            $said = $refusal[1] ?? null;
            self::assertIsString($said);
            // The Rust crate's sentence holds `{what}`, or `{reason}` for what a store said.
            $what = str_contains($said, '{reason}') ? '{reason}' : '{what}';
            self::assertSame($said, $reason->message($what), $reason->value);
        }
    }
}
