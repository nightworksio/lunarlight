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
    /**
     * The crate's kinds of refusal this package passes over: a critical header and an unfit key,
     * which it names `algorithm`, and a time that is not accepted, whose words name which time and
     * which the package does not tell apart. PHP reaches them through the extension alone.
     */
    private const array PASSED_OVER_KINDS = ['critical', 'unfit_key', 'outside_tolerance'];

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
        $all = Tables::of('webhook')['REFUSALS'] ?? null;
        self::assertIsArray($all);
        $refusals = [];
        foreach ($all as $refusal) {
            self::assertIsArray($refusal);
            if (!\in_array($refusal[0] ?? null, self::PASSED_OVER_KINDS, true)) {
                $refusals[] = $refusal;
            }
        }
        foreach (self::PASSED_OVER_KINDS as $kind) {
            self::assertContains($kind, array_column($all, 0), 'a kind passed over is one the crate has');
        }
        $reasons = array_values(array_filter(
            Reason::cases(),
            static fn(Reason $reason): bool => !\in_array($reason->value, self::PASSED_OVER_KINDS, true),
        ));
        self::assertSame(array_column($refusals, 0), array_column($reasons, 'value'));
        foreach ($reasons as $at => $reason) {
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
