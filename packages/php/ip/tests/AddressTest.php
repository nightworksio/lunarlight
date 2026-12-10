<?php

declare(strict_types=1);

namespace Lunarlight\Ip\Tests;

use Lunarlight\Ip\Address;
use Lunarlight\Ip\Form;
use Lunarlight\Ip\IpError;
use Lunarlight\Ip\Range;
use Lunarlight\Ip\Reason;
use Lunarlight\Ip\Special;
use PHPUnit\Framework\TestCase;
use RuntimeException;

/** What the vectors do not ask: the API around the answers, and the edges between them. */
final class AddressTest extends TestCase
{
    public function testAnAddressIsItsBytes(): void
    {
        $address = Address::read('192.0.2.1');
        self::assertSame("\xc0\x00\x02\x01", $address->bytes());
        self::assertTrue($address->same(Address::ofBytes("\xc0\x00\x02\x01")));
        self::assertFalse($address->same(Address::read('::ffff:192.0.2.1')));
        self::assertTrue($address->same(Address::read('::ffff:192.0.2.1')->unmapped()));
        self::assertSame($address, $address->unmapped());
        self::assertSame('::1', (string) Address::ofBytes(str_repeat("\0", 15) . "\1"));
        $this->expectExceptionObject(new IpError(Reason::Address));
        Address::ofBytes('abc');
    }

    public function testARefusalSaysItsKindAndNothingOfTheText(): void
    {
        try {
            Address::read('fe80::1%secret');
            self::fail('a zone is read');
        } catch (IpError $refused) {
            self::assertSame(Reason::Zone, $refused->reason());
            self::assertSame('zone', $refused->kind());
            self::assertSame('the address names a zone, which means nothing off this machine', $refused->getMessage());
        }
    }

    public function testARangeIsAroundAnAddress(): void
    {
        $range = Range::around(Address::read('2001:db8:1:2:3:4:5:6'), 64);
        self::assertSame('2001:db8:1:2::', (string) $range->first());
        self::assertSame('2001:db8:1:2:ffff:ffff:ffff:ffff', (string) $range->last());
        self::assertSame(64, $range->prefix());
        self::assertSame('2001:db8:1:2::/64', (string) Range::key(Address::read('2001:db8:1:2::9')));
        $this->expectExceptionObject(new IpError(Reason::Prefix));
        Range::around(Address::read('192.0.2.1'), -1);
    }

    public function testAnAddressSaysWhatItCarriesAndWhichBlocksHoldIt(): void
    {
        self::assertNull(Address::read('192.0.2.1')->carried());
        $carried = Address::read('2001:0:4136:e378:8000:63bf:3fff:fdd2')->carried();
        self::assertSame(Form::Teredo, $carried?->form);
        self::assertSame('192.0.2.45', (string) $carried->ipv4);
        self::assertSame('65.54.227.120', (string) $carried->server);
        // The registry is read once, by the first test that asks it, so this one reads each flag.
        $flags = static fn(string $address): array => array_map(static fn(Special $block): array => [
            $block->source,
            $block->destination,
            $block->forwardable,
            $block->globallyReachable,
            $block->reservedByProtocol,
        ], Address::read($address)->special());
        self::assertSame([[true, false, false, false, true]], $flags('0.0.0.1'));
        self::assertSame([[true, true, false, false, true]], $flags('169.254.0.1'));
        self::assertSame([[true, true, true, false, false]], $flags('10.0.0.1'));
        self::assertSame([[true, true, true, null, false]], $flags('2002::1'));
        $blocks = Address::read('192.0.0.9')->special();
        self::assertSame(['192.0.0.0/24', '192.0.0.9/32'], array_map(
            static fn(Special $block): string => (string) $block->range,
            $blocks,
        ));
        self::assertTrue($blocks[1]->globallyReachable);
        self::assertSame([], Address::read('8.8.8.8')->special());
    }

    public function testARegistryThatCannotBeReadIsAnError(): void
    {
        self::assertCount(\count(Special::blocks()), Special::blocks('special.txt'));
        try {
            Special::blocks('../README.md');
            self::fail('a file outside data/ is read');
        } catch (RuntimeException $error) {
            self::assertSame('../README.md names no file of data/', $error->getMessage());
        }
        $this->expectExceptionObject(new RuntimeException('data/absent.txt cannot be read'));
        Special::blocks('absent.txt');
    }
}
