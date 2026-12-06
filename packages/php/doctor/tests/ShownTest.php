<?php

declare(strict_types=1);

namespace Lunarlight\Doctor\Tests;

use Lunarlight\Doctor\Shown;
use PHPUnit\Framework\TestCase;

/** What the vectors do not ask of {@see Shown}: every character, and text that is not UTF-8. */
final class ShownTest extends TestCase
{
    /** The characters that are escaped, by their first and last code points. */
    private const array LISTED = [
        [0x0, 0x1F], [0x7F, 0x9F], [0xAD, 0xAD], [0x61C, 0x61C], [0x180E, 0x180E], [0x200B, 0x200F],
        [0x2028, 0x202E], [0x2060, 0x206F], [0xFEFF, 0xFEFF], [0xFFF9, 0xFFFB], [0x13430, 0x1343F],
        [0x1BCA0, 0x1BCA3], [0x1D173, 0x1D17A], [0xE0000, 0xE007F],
    ];

    public function testAValueHasEveryControlCharacterLineBreaksIncludedWrittenAsItsEscape(): void
    {
        self::assertSame(
            'a\nb\r\nc\td\u{0}e\u{1b}[31mf\u{7f}g\u{85}h\u{202e}i',
            Shown::value("a\nb\r\nc\td\0e\u{1b}[31mf\u{7f}g\u{85}h\u{202e}i"),
        );
        self::assertSame('naïve "café" \\ ✓', Shown::value('naïve "café" \\ ✓'));
    }

    public function testTextOfSeveralLinesKeepsThemAndEscapesWhatIsInThem(): void
    {
        self::assertSame(
            "first\nsecond\n\\u{1b}[2Jthird\\rfourth\\u{2028}fifth",
            Shown::lines("first\r\nsecond\n\u{1b}[2Jthird\rfourth\u{2028}fifth"),
        );
        self::assertSame("ended\n", Shown::lines("ended\r\n"));
        self::assertSame("two\\r\nthree", Shown::lines("two\r\r\nthree\r"));
        self::assertSame('', Shown::lines(''));
    }

    public function testTextThatIsNotUtf8IsReadAsWellAsItCanBe(): void
    {
        self::assertSame("a\u{FFFD}\\u{1b}\u{FFFD}", Shown::value("a\xFF\u{1b}\xE1\x80"));
        self::assertSame("\u{FFFD}\n\\t\u{FFFD}", Shown::lines("\xF0\x90\x80\r\n\t\xC0"));
    }

    public function testALongTextIsReadWhole(): void
    {
        $long = str_repeat("na\u{ef}ve \u{65e5}\u{672c} \u{1F469} ", 200_000);
        self::assertSame("{$long}\u{FFFD}{$long}", Shown::value("{$long}\xFF{$long}"));
    }

    /**
     * The list is a class of characters, so where it begins and ends is what can be wrong: each end
     * of each range is escaped, and the character on the other side of it is not, unless it is on
     * the list too.
     */
    public function testTheEscapedCharactersAreTheListedOnesAndNoOthers(): void
    {
        $count = 0;
        foreach (self::LISTED as [$first, $last]) {
            foreach ([$first - 1, $first, intdiv($first + $last, 2), $last, $last + 1] as $point) {
                $character = self::character($point);
                $listed = self::listed($point);
                $expected = match (true) {
                    !$listed => $character,
                    $point === 0x9 => '\t',
                    $point === 0xA => '\n',
                    $point === 0xD => '\r',
                    default => \sprintf('\u{%x}', $point),
                };
                self::assertSame($expected, Shown::value($character), \sprintf('U+%04X', $point));
                $count += (int) $listed;
            }
        }
        self::assertSame(14 * 3, $count);
        foreach ([0x20, 0x7E, 0xA0, 0xE9, 0x2713, 0xFE0F, 0x202F, 0x2027, 0x205F, 0x10FFFF] as $point) {
            self::assertSame(self::character($point), Shown::value(self::character($point)));
        }
    }

    private static function listed(int $point): bool
    {
        foreach (self::LISTED as [$first, $last]) {
            if ($point >= $first && $point <= $last) {
                return true;
            }
        }

        return false;
    }

    /** The character at `point`, in UTF-8, written out here so the test leans on no extension. */
    private static function character(int $point): string
    {
        return match (true) {
            $point < 0 => '',
            $point < 0x80 => \chr($point),
            $point < 0x800 => \chr(0xC0 | $point >> 6) . \chr(0x80 | $point & 0x3F),
            $point < 0x10000 => \chr(0xE0 | $point >> 12) . \chr(0x80 | $point >> 6 & 0x3F) . \chr(0x80 | $point & 0x3F),
            default => \chr(0xF0 | $point >> 18) . \chr(0x80 | $point >> 12 & 0x3F)
                . \chr(0x80 | $point >> 6 & 0x3F) . \chr(0x80 | $point & 0x3F),
        };
    }
}
