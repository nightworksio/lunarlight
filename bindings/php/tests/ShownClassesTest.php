<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Exception;
use Lunarlight\Shown\Shown;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use ValueError;

/**
 * `Shown` of `Lunarlight\Shown\`, for what the vectors do not ask: every character, text that is
 * not UTF-8, and the lists of characters, which are the crate's tables.
 */
final class ShownClassesTest extends TestCase
{
    /** The format characters, by their first and last code points. */
    private const array FORMAT = [
        [0xAD, 0xAD], [0x600, 0x605], [0x61C, 0x61C], [0x6DD, 0x6DD], [0x70F, 0x70F], [0x890, 0x891],
        [0x8E2, 0x8E2], [0x180E, 0x180E], [0x200B, 0x200F], [0x202A, 0x202E], [0x2060, 0x206F],
        [0xFEFF, 0xFEFF], [0xFFF9, 0xFFFB], [0x110BD, 0x110BD], [0x110CD, 0x110CD], [0x13430, 0x1343F],
        [0x1BCA0, 0x1BCA3], [0x1D173, 0x1D17A], [0xE0000, 0xE007F],
    ];

    /** The line and paragraph separators, which are invisible and no format characters. */
    private const array SEPARATORS = [[0x2028, 0x2029]];

    /** The blanks that are no format characters, which are invisible. */
    private const array BLANK = [
        [0x34F, 0x34F], [0x115F, 0x1160], [0x180B, 0x180D], [0x180F, 0x180F], [0x3164, 0x3164],
        [0xFE00, 0xFE0E], [0xFFA0, 0xFFA0], [0xE0100, 0xE01EF],
    ];

    /** The control characters, which are escaped and are neither. */
    private const array CONTROLS = [[0x0, 0x1F], [0x7F, 0x9F]];

    public function testAValueHasEveryControlCharacterLineBreaksIncludedWrittenAsItsEscape(): void
    {
        self::assertSame(
            'a\nb\r\nc\td\u{0}e\u{1b}[31mf\u{7f}g\u{85}h\u{202e}i',
            Shown::value("a\nb\r\nc\td\0e\u{1b}[31mf\u{7f}g\u{85}h\u{202e}i"),
        );
        self::assertSame('naïve "café" / ✓', Shown::value('naïve "café" / ✓'));
    }

    public function testABackslashIsWrittenAsTwoSoThatNoTextReadsAsAnEscape(): void
    {
        self::assertSame('a\nb', Shown::value("a\nb"));
        self::assertSame('a\\\\nb', Shown::value('a\\nb'));
        self::assertSame('C:\\\\work', Shown::value('C:\\work'));
        self::assertSame("a\\\\\nb\\\\", Shown::lines("a\\\r\nb\\"));
        self::assertSame('\\\\xff\\xff', Shown::bytes("\\xff\xFF"));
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

    public function testAByteThatIsNoTextIsShownAsItself(): void
    {
        self::assertSame('caf\xe9\n', Shown::bytes("caf\xE9\n"));
        self::assertSame('a\xff…', Shown::within("a\xFF\xFF", 8));
        self::assertSame(['a\xff', 'b'], Shown::wrapped("a\xFF\nb", 9));
        self::assertSame('a…cd', Shown::within("a\xFFbcd", 6, true));
        self::assertSame('ab...g', Shown::within('abcdefg', 6, middle: true, mark: '...'));
        self::assertSame(['a/path', 'b'], Shown::wrapped('a/path b', 3, true));
        self::assertSame(2, Shown::columns("a\xFF"));
    }

    public function testAWidthBelowZeroIsRefused(): void
    {
        foreach ([Shown::within(...), Shown::wrapped(...)] as $held) {
            try {
                $held('a', -1);
                self::fail('a width below zero was taken');
            } catch (ValueError $refused) {
                self::assertSame('a width is a count from 0, not -1', $refused->getMessage());
            }
        }
    }

    public function testALongTextIsReadWhole(): void
    {
        $long = str_repeat("na\u{ef}ve \u{65e5}\u{672c} \u{1F469} ", 200_000);
        self::assertSame("{$long}\u{FFFD}{$long}", Shown::value("{$long}\xFF{$long}"));
    }

    /**
     * The lists are classes of characters, so where each range begins and ends is what can be
     * wrong: each end of each range is on its list, and the character on the other side of it is
     * not, unless a range beside it holds it.
     */
    public function testTheEscapedCharactersAreTheListedOnesAndNoOthers(): void
    {
        $count = 0;
        foreach ([...self::FORMAT, ...self::SEPARATORS, ...self::BLANK, ...self::CONTROLS] as [$first, $last]) {
            foreach ([$first - 1, $first, intdiv($first + $last, 2), $last, $last + 1] as $point) {
                $character = self::character($point);
                $format = self::in(self::FORMAT, $point);
                $invisible = $format || self::in(self::SEPARATORS, $point) || self::in(self::BLANK, $point);
                $listed = $invisible || self::in(self::CONTROLS, $point);
                $expected = match (true) {
                    !$listed => $character,
                    $point === 0x9 => '\t',
                    $point === 0xA => '\n',
                    $point === 0xD => '\r',
                    default => \sprintf('\u{%x}', $point),
                };
                $named = \sprintf('U+%04X', $point);
                self::assertSame($expected, Shown::value($character), $named);
                self::assertSame($format, Shown::isFormat($character), $named);
                self::assertSame($invisible, Shown::isInvisible($character), $named);
                $count += (int) $listed;
            }
        }
        // Three of each range, the two separators on either side of the embeddings, and the
        // Mongolian vowel separator and the selectors on either side of it.
        self::assertSame(30 * 3 + 2 + 4, $count);
        foreach ([0x20, 0x7E, 0xA0, 0xE9, 0x2713, 0xFE0F, 0x202F, 0x2027, 0x205F, 0x10FFFF] as $point) {
            self::assertSame(self::character($point), Shown::value(self::character($point)));
        }
    }

    public function testOnlyOneCharacterIsAskedOf(): void
    {
        foreach (['', "\u{200b}\u{200b}", "a\u{200b}", "\u{200b}\n", "\xE2\x80", "\u{2028}a"] as $text) {
            self::assertFalse(Shown::isFormat($text), bin2hex($text));
            self::assertFalse(Shown::isInvisible($text), bin2hex($text));
            self::assertFalse(Shown::isDefaultIgnorable($text), bin2hex($text));
        }
    }

    public function testTheFormatCharactersAreTheRustCrates(): void
    {
        // Each range of the Rust crate is written as the code points of its ends.
        self::assertSame(Tables::of('shown')['FORMAT'] ?? null, self::ranges(Shown::FORMAT));
        self::assertCount(19, self::ranges(Shown::FORMAT));
    }

    public function testTheBlanksAreTheRustCrates(): void
    {
        self::assertSame(Tables::of('shown')['BLANK'] ?? null, self::ranges(Shown::BLANK));
        self::assertCount(8, self::ranges(Shown::BLANK));
    }

    public function testTheLineSeparatorsAreTheRustCrates(): void
    {
        self::assertSame(Tables::of('shown')['LINE_SEPARATORS'] ?? null, [0x2028, 0x2029]);
        self::assertSame(self::ranges(Shown::LINE_SEPARATORS), [[0x2028, 0x2028], [0x2029, 0x2029]]);
    }

    /**
     * The ranges of a PCRE character class body of `\x{…}` and `\x{…}-\x{…}`.
     *
     * @return list<array{int, int}>
     */
    private static function ranges(string $class): array
    {
        preg_match_all(
            '/\\\\x\{([0-9a-f]+)\}(?:-\\\\x\{([0-9a-f]+)\})?/',
            $class,
            $ranges,
            PREG_SET_ORDER | PREG_UNMATCHED_AS_NULL,
        );
        self::assertSame(
            $class,
            implode('', array_map(static fn(array $range): string => (string) $range[0], $ranges)),
            'the class is ranges and nothing else',
        );

        return array_map(
            static fn(array $range): array => [
                (int) hexdec((string) $range[1]),
                (int) hexdec($range[2] ?? (string) $range[1]),
            ],
            $ranges,
        );
    }

    public function testItIsNeitherMadeNorSerialised(): void
    {
        $class = new ReflectionClass(Shown::class);
        self::assertTrue($class->isFinal());
        try {
            $class->newInstance();
            self::fail('a Shown was made');
        } catch (Exception $refused) {
            self::assertSame('You cannot instantiate this class from PHP.', $refused->getMessage());
        }
    }

    /** @param list<array{int, int}> $ranges */
    private static function in(array $ranges, int $point): bool
    {
        foreach ($ranges as [$first, $last]) {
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
            $point < 0x10000 => \chr(0xE0 | $point >> 12) . \chr(0x80 | $point >> 6 & 0x3F)
                . \chr(0x80 | $point & 0x3F),
            default => \chr(0xF0 | $point >> 18) . \chr(0x80 | $point >> 12 & 0x3F)
                . \chr(0x80 | $point >> 6 & 0x3F) . \chr(0x80 | $point & 0x3F),
        };
    }
}
