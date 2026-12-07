<?php

declare(strict_types=1);

namespace Lunarlight\Http\Tests;

use Lunarlight\Http\Internal\Punycode;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * The package's own reading of Punycode, which a host name is checked with where ext-intl is not
 * loaded. Where it is, as in this suite, no URL reaches it, so it is read here directly.
 */
final class PunycodeTest extends TestCase
{
    public function testALabelDecodesToItsCodePoints(): void
    {
        self::assertSame([0x62, 0xFC, 0x63, 0x68, 0x65, 0x72], Punycode::decode('bcher-kva'));
        self::assertSame([0x1F600], Punycode::decode('e28h'));
        // The last code point there is: its distance from the first is scaled down step by step.
        self::assertSame([0x10_FFFD], Punycode::decode('bn32g'));
        self::assertSame([0x61, 0x62, 0x63], Punycode::decode('abc-'));
        self::assertSame([], Punycode::decode(''));
    }

    /** @return iterable<string, array{string}> */
    public static function refused(): iterable
    {
        yield 'a byte above ASCII before the last hyphen' => ["\u{E9}-abc"];
        yield 'a character that is no digit' => ['abc-!'];
        yield 'a digit in capitals' => ['bcher-KVA'];
        yield 'a run of digits that ends nowhere' => ['abc-9'];
        yield 'a number too large for 31 bits' => ['99999999999'];
        yield 'a code point past the last' => ['en32g'];
        yield 'half of a pair of surrogates' => ['ib9b'];
    }

    #[DataProvider('refused')]
    public function testWhatIsNoPunycodeDecodesToNothing(string $text): void
    {
        self::assertNull(Punycode::decode($text));
    }
}
