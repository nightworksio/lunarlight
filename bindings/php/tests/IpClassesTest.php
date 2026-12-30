<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Ip\Address;
use Lunarlight\Ip\Carried;
use Lunarlight\Ip\Form;
use Lunarlight\Ip\IpError;
use Lunarlight\Ip\Range;
use Lunarlight\Ip\Reason;
use Lunarlight\Ip\Special;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;
use Throwable;
use TypeError;

/**
 * `Address`, `Carried`, `Special`, `Range` and `IpError` of `Lunarlight\Ip\`, for what the vectors
 * do not ask: the crate's bounds and words, an address of bytes and its bytes, what a refusal holds
 * and says by its message's id, and that only the extension makes a value, which nothing changes.
 */
final class IpClassesTest extends TestCase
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

    /** @return array<string, array{Closure(): mixed, Reason}> */
    public static function refusals(): array
    {
        return [
            'an empty text' => [static fn(): Address => Address::read(''), Reason::Empty],
            'an address a byte too long' => [
                static fn(): Address => Address::read(str_repeat('1', 46)),
                Reason::TooLong,
            ],
            'a zone' => [static fn(): Address => Address::read('fe80::1%eth0'), Reason::Zone],
            'a zero before a digit' => [static fn(): Address => Address::read('010.0.0.1'), Reason::Address],
            'brackets' => [static fn(): Address => Address::read('[::1]'), Reason::Address],
            'five bytes' => [static fn(): Address => Address::ofBytes('12345'), Reason::Address],
            'no bytes' => [static fn(): Address => Address::ofBytes(''), Reason::Address],
            'a range a byte too long' => [static fn(): Range => Range::read(str_repeat('1', 50)), Reason::TooLong],
            'a prefix past the address' => [static fn(): Range => Range::read('192.0.2.0/33'), Reason::Prefix],
            'a zero before a prefix' => [static fn(): Range => Range::read('192.0.2.0/024'), Reason::Prefix],
            'a bit past the prefix' => [static fn(): Range => Range::read('10.0.0.1/8'), Reason::HostBits],
            'a negative prefix around' => [
                static fn(): Range => Range::around(Address::read('192.0.2.77'), -1),
                Reason::Prefix,
            ],
            'a prefix past a byte around' => [
                static fn(): Range => Range::around(Address::read('192.0.2.77'), 256),
                Reason::Prefix,
            ],
            'a prefix past the address around' => [
                static fn(): Range => Range::around(Address::read('192.0.2.77'), 33),
                Reason::Prefix,
            ],
            'fewer than 96 bits around an IPv4-mapped address' => [
                static fn(): Range => Range::around(Address::read('::ffff:192.0.2.77'), 64),
                Reason::Prefix,
            ],
        ];
    }

    /** @param Closure(): mixed $refused */
    #[DataProvider('refusals')]
    public function testARefusalSaysItsReasonAndNothingOfTheText(Closure $refused, Reason $reason): void
    {
        try {
            $refused();
        } catch (IpError $error) {
            self::assertSame($reason, $error->reason);
            self::assertSame($reason, $error->reason());
            self::assertSame($reason->value, $error->kind());
            self::assertSame($reason->says(), $error->getMessage());
            self::assertSame(['id' => 'ip.' . $reason->value, 'arguments' => []], $error->said());
            self::assertSame(RuntimeException::class, get_parent_class($error));

            return;
        }
        self::fail('nothing was refused');
    }

    public function testTheLongestAddressIsRead(): void
    {
        $longest = '0000:0000:0000:0000:0000:ffff:255.255.255.255';

        self::assertSame(Address::MOST_BYTES, \strlen($longest));
        self::assertSame('::ffff:255.255.255.255', (string) Address::read($longest));
    }

    public function testAnAddressIsWrittenOneWayAndKeepsItsFamily(): void
    {
        $six = Address::read('2001:DB8:0:0:0:0:0:1');
        $mapped = Address::read('::FFFF:c000:0201');

        self::assertSame('2001:db8::1', (string) $six);
        self::assertSame(6, $six->version());
        self::assertSame('::ffff:192.0.2.1', (string) $mapped);
        self::assertSame(6, $mapped->version());
        self::assertSame('192.0.2.1', (string) $mapped->unmapped());
        self::assertSame(4, $mapped->unmapped()->version());
        self::assertSame((string) $six, (string) $six->unmapped());
        self::assertFalse($mapped->same($mapped->unmapped()));
        self::assertTrue($mapped->unmapped()->same(Address::read('192.0.2.1')));
    }

    public function testAnAddressIsItsBytesInTheOrderANetworkSendsThem(): void
    {
        $four = Address::ofBytes("\xc0\x00\x02\x01");
        $six = Address::ofBytes("\x20\x01\x0d\xb8" . str_repeat("\0", 11) . "\x01");

        self::assertSame('192.0.2.1', (string) $four);
        self::assertSame("\xc0\x00\x02\x01", $four->bytes());
        self::assertSame('2001:db8::1', (string) $six);
        self::assertSame(16, \strlen($six->bytes()));
        $mapped = Address::read('::ffff:192.0.2.1');
        self::assertTrue(Address::ofBytes($mapped->bytes())->same($mapped));
    }

    public function testACarriedAddressSaysItsFormAndTheAddressesItHolds(): void
    {
        $teredo = Address::read('2001:0:4136:e378:8000:63bf:3fff:fdd2')->carried();
        $sixToFour = Address::read('2002:c000:201::1')->carried();

        self::assertInstanceOf(Carried::class, $teredo);
        self::assertSame(Form::Teredo, $teredo->form);
        self::assertSame('192.0.2.45', (string) $teredo->ipv4);
        self::assertSame('65.54.227.120', (string) $teredo->server);
        self::assertInstanceOf(Carried::class, $sixToFour);
        self::assertSame(Form::SixToFour, $sixToFour->form);
        self::assertSame('192.0.2.1', (string) $sixToFour->ipv4);
        self::assertNull($sixToFour->server);
        self::assertNull(Address::read('192.0.2.1')->carried());
        self::assertNull(Address::read('::1')->carried());
    }

    public function testEveryBlockThatHoldsAnAddressIsSaidTheWidestFirst(): void
    {
        $blocks = Address::read('2001:0:4136:e378:8000:63bf:3fff:fdd2')->special();
        [$private] = Address::read('10.1.2.3')->special();

        self::assertSame(
            [['2001::/23', 'IETF Protocol Assignments'], ['2001::/32', 'TEREDO']],
            array_map(static fn(Special $block): array => [(string) $block->range, $block->name], $blocks),
        );
        self::assertNull($blocks[1]->globallyReachable);
        self::assertSame(
            ['10.0.0.0/8', 'Private-Use', true, true, true, false, false],
            [
                (string) $private->range,
                $private->name,
                $private->source,
                $private->destination,
                $private->forwardable,
                $private->globallyReachable,
                $private->reservedByProtocol,
            ],
        );
        self::assertSame([], Address::read('8.8.8.8')->special());
        self::assertTrue(Address::read('8.8.8.8')->public());
        self::assertFalse(Address::read('10.1.2.3')->public());
    }

    public function testARangeIsItsFirstAddressAndItsPrefix(): void
    {
        $range = Range::read('192.0.2.0/24');
        $one = Range::read('192.0.2.1');

        self::assertSame('192.0.2.0/24', (string) $range);
        self::assertSame('192.0.2.0', (string) $range->first());
        self::assertSame('192.0.2.255', (string) $range->last());
        self::assertSame(24, $range->prefix());
        self::assertSame('192.0.2.1/32', (string) $one);
        self::assertSame('::fffe:ffff:ffff', (string) Range::read('::/80')->last());
    }

    public function testARangeHoldsAnIpv4MappedAddressAsTheHostItMaps(): void
    {
        $range = Range::read('192.0.2.0/24');
        $mapped = Range::read('::ffff:192.0.2.0/120');

        self::assertTrue($range->contains(Address::read('192.0.2.77')));
        self::assertTrue($range->contains(Address::read('::ffff:192.0.2.77')));
        self::assertFalse($range->contains(Address::read('192.0.3.1')));
        self::assertTrue($mapped->contains(Address::read('192.0.2.77')));
        self::assertFalse(Range::read('::/0')->contains(Address::read('192.0.2.77')));
    }

    public function testAroundMasksTheBitsPastThePrefix(): void
    {
        self::assertSame('192.0.2.0/24', (string) Range::around(Address::read('192.0.2.77'), 24));
        self::assertSame('0.0.0.0/0', (string) Range::around(Address::read('192.0.2.77'), 0));
        self::assertSame('::ffff:192.0.2.0/120', (string) Range::around(Address::read('::ffff:192.0.2.77'), 120));
    }

    public function testAClientIsCountedByItsKey(): void
    {
        self::assertSame('192.0.2.77/32', (string) Range::key(Address::read('192.0.2.77')));
        self::assertSame('192.0.2.77/32', (string) Range::key(Address::read('::ffff:192.0.2.77')));
        self::assertSame('2001:db8:1:2::/64', (string) Range::key(Address::read('2001:db8:1:2:3:4:5:6')));
    }

    public function testWhatOnlyTheExtensionMakesIsNotMadeElsewhere(): void
    {
        foreach ([Address::class, Carried::class, Special::class, Range::class, IpError::class] as $class) {
            $scope = self::class;
            self::assertSame("Call to private {$class}::__construct() from scope {$scope}", self::made($class));
        }
    }

    public function testAValueIsReadOnlyAndHoldsNothingElse(): void
    {
        $carried = Address::read('::ffff:192.0.2.1')->carried();
        [$special] = Address::read('10.1.2.3')->special();
        self::assertNotNull($carried);
        $values = [
            [$carried, 'form'],
            [$special, 'name'],
            [Address::read('192.0.2.1'), null],
            [Range::read('192.0.2.0/24'), null],
        ];
        foreach ($values as [$value, $property]) {
            $class = $value::class;
            if ($property !== null) {
                self::assertSame('No setter available for this property.', self::written($value, $property));
            }
            self::assertSame("Cannot create dynamic property {$class}::\$more", self::written($value, 'more'));
            $serialised = static function () use ($value): void {
                serialize($value);
            };
            self::assertSame("Serialization of '{$class}' is not allowed", self::refusal($serialised));
        }
    }

    /** What making an object of `class` from outside the extension throws, by its message. */
    private static function made(string $class): string
    {
        return self::refusal(static function () use ($class): void {
            new $class();
        });
    }

    /** What writing `property` of `value` throws, by its message. */
    private static function written(object $value, string $property): string
    {
        return self::refusal(static function () use ($value, $property): void {
            // @phpstan-ignore property.dynamicName (each value's own property, written on purpose, to be refused)
            $value->{$property} = 1;
        });
    }

    /** What `call` throws, by its message. */
    private static function refusal(Closure $call): string
    {
        try {
            $call();
        } catch (Throwable $refused) {
            return $refused->getMessage();
        }
        self::fail('nothing was refused');
    }

    /** A text a parser reads that is no UTF-8 is refused before it is read, as no address is one. */
    public function testATextThatIsNoUtf8IsNoAddress(): void
    {
        foreach ([
            static fn(): mixed => Address::read("\xff"),
            static fn(): mixed => Range::read("10.0.0.0/\xff"),
        ] as $read) {
            try {
                $read();
                self::fail('bytes that are no UTF-8 were read');
            } catch (TypeError) {
                self::addToAssertionCount(1);
            }
        }
    }
}
