<?php

declare(strict_types=1);

namespace Lunarlight\Bytes\Tests;

use Lunarlight\Bytes\PcreFailed;
use Lunarlight\Bytes\Text;
use PHPUnit\Framework\Attributes\RunInSeparateProcess;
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
            self::assertTrue(Text::white($space), dechex($point));
            self::assertFalse(Text::white("{$space}{$space}"), dechex($point));
        }
        foreach ([0x1C, 0x1F, 0x200B, 0x2060, 0xFEFF, 0x180E] as $point) {
            $other = mb_chr($point, 'UTF-8');
            self::assertSame($other, Text::trimmed($other), dechex($point));
            self::assertSame(["a{$other}b"], Text::words("a{$other}b"), dechex($point));
            self::assertFalse(Text::white($other), dechex($point));
        }
        foreach (['', "\xC2", "\xE3\x80", "\x85", "\xE2\x80\xA8\x0A"] as $none) {
            self::assertFalse(Text::white($none), bin2hex($none));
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

    /**
     * A long run of spaces that does not reach the end is read once, also by PCRE without its JIT,
     * which would read it again from each of its characters were the end tried at every one: this
     * one would take minutes.
     * A pattern compiled before keeps its JIT, so this has a process of its own.
     */
    #[RunInSeparateProcess]
    public function testALongRunOfSpacesInsideATextIsReadOnce(): void
    {
        $jit = ini_set('pcre.jit', '0');
        try {
            $run = str_repeat(" \u{3000}", 100_000);
            self::assertSame("a{$run}b", Text::trimmed("{$run}a{$run}b{$run}"));
            self::assertSame('', Text::trimmed($run));
        } finally {
            ini_set('pcre.jit', (string) $jit);
        }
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

    public function testATextIsQuotedAsRustWritesItsDebug(): void
    {
        self::assertSame('"width"', Text::debugQuoted('width'));
        self::assertSame('""', Text::debugQuoted(''));
        self::assertSame(
            '"a\\"\\\\\\t\\n\\r\\0\\u{1}\\u{85}' . "\u{E9}\"",
            Text::debugQuoted("a\"\\\t\n\r\0\x01\u{85}\u{E9}"),
        );
        self::assertSame("\"\u{FFFD}1\u{FFFD}\"", Text::debugQuoted("\xFF1\xC3"), 'a piece that is no UTF-8 is U+FFFD');
        self::assertSame(
            '"\\u{301}x\\u{301} \\u{a0}\\u{200b}\\u{e000}\\u{2028}\\u{2029}\\u{feff}\\u{7f}\\u{3000}"',
            Text::debugQuoted("\u{301}x\u{301} \u{A0}\u{200B}\u{E000}\u{2028}\u{2029}\u{FEFF}\x7F\u{3000}"),
            'what shows as nothing, or as a space that is not U+0020, is its escape',
        );
        self::assertSame(
            "\"'\u{1F600}\u{4E2D}\"",
            Text::debugQuoted("'\u{1F600}\u{4E2D}"),
            'what prints is written as it is',
        );
    }
}
