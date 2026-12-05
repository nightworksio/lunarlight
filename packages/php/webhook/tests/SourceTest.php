<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Tests;

use Lunarlight\Tools\Files;
use Lunarlight\Webhook\Reason;
use Lunarlight\Webhook\Vendor;
use PHPUnit\Framework\TestCase;

/** What is written in two languages is the same in both. */
final class SourceTest extends TestCase
{
    public function testTheCatalogueHasTheSameVendors(): void
    {
        $source = Files::read(Files::repository('crates/lunarlight-webhook/src/vendors.rs'));
        preg_match_all('/^    name: "(.+)",$/m', $source, $named);
        $vendors = array_column(Vendor::cases(), 'value');
        sort($named[1]);
        sort($vendors);

        self::assertSame($named[1], $vendors);
        foreach (Vendor::cases() as $vendor) {
            self::assertSame($vendor->value, $vendor->scheme()->name);
        }
    }

    public function testARefusalHasTheSameKindAndSaysTheSame(): void
    {
        $source = Files::read(Files::repository('crates/lunarlight-webhook/src/refused.rs'));
        preg_match_all('/^            Self::.+ => "(.+)",$/m', $source, $kinds);

        self::assertSame($kinds[1], array_column(Reason::cases(), 'value'));
        foreach (Reason::cases() as $reason) {
            self::assertStringContainsString('"' . $reason->message('{what}'), $source);
        }
    }
}
