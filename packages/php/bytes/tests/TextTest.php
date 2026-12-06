<?php

declare(strict_types=1);

namespace Lunarlight\Bytes\Tests;

use Lunarlight\Bytes\PcreFailed;
use Lunarlight\Bytes\Text;
use PHPUnit\Framework\TestCase;

final class TextTest extends TestCase
{
    /** Every character of Unicode's White_Space, which is more than PHP's `trim()` takes. */
    private const array SPACES = [
        0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x20, 0x85, 0xA0, 0x1680, 0x2000, 0x2001, 0x2002, 0x2003, 0x2004, 0x2005,
        0x2006, 0x2007, 0x2008, 0x2009, 0x200A, 0x2028, 0x2029, 0x202F, 0x205F, 0x3000,
    ];

    public function testTheWhiteSpaceOfUnicodeIsTrimmedAndSeparatesWords(): void
    {
        foreach (self::SPACES as $point) {
            $space = mb_chr($point, 'UTF-8');
            self::assertSame('a b', Text::trimmed("{$space}a b{$space}{$space}"), dechex($point));
            self::assertSame('', Text::trimmed($space), dechex($point));
            self::assertSame(['a', 'b'], Text::words("{$space}a{$space}{$space}b"), dechex($point));
        }
        foreach ([0x1C, 0x1F, 0x200B, 0x2060, 0xFEFF, 0x180E] as $point) {
            $other = mb_chr($point, 'UTF-8');
            self::assertSame($other, Text::trimmed($other), dechex($point));
            self::assertSame(["a{$other}b"], Text::words("a{$other}b"), dechex($point));
        }
    }

    public function testOnlyWhatIsAroundATextIsTrimmed(): void
    {
        self::assertSame("a \n b", Text::trimmed(" \t a \n b \n"));
        self::assertSame("a\n", Text::trimmed("a\n") . "\n", 'a line break at the end is white space like any other');
        self::assertSame('', Text::trimmed(''));
        self::assertSame([], Text::words(''));
        self::assertSame([], Text::words(" \u{3000} "));
        self::assertSame(['one'], Text::words('one'));
    }

    public function testWhatIsNoTextIsNotReadAsAnEmptyOne(): void
    {
        foreach ([Text::trimmed(...), Text::words(...)] as $read) {
            try {
                $read(" \xFF ");
                self::fail('bytes that are no UTF-8 were read');
            } catch (PcreFailed $failed) {
                self::assertSame(
                    'PCRE gave up on a text: Malformed UTF-8 characters, possibly incorrectly encoded',
                    $failed->getMessage(),
                );
            }
        }
    }

    public function testATextIsCutAtTheFirstSeparator(): void
    {
        self::assertSame(['a', 'b=c'], Text::cut('a=b=c', '='));
        self::assertSame(['', ''], Text::cut('=', '='));
        self::assertSame(['https', 'host/path'], Text::cut('https://host/path', '://'));
        self::assertSame(['a', ''], Text::cut('a://', '://'));
        self::assertNull(Text::cut('abc', '='));
        self::assertNull(Text::cut('', '='));
    }
}
