<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Tests;

use Lunarlight\Bytes\Utf8;
use Lunarlight\Statement\Internal\Text;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\RunInSeparateProcess;
use PHPUnit\Framework\TestCase;

/**
 * Text is put in small letters and capitals as the Rust engine puts it, with no extension of
 * PHP's: each case here is what Rust's `to_lowercase` and `to_uppercase` answer.
 */
final class TextTest extends TestCase
{
    /**
     * White space is taken from either end of a text, and a long run of it in the middle is read
     * once, also by PCRE without its JIT: tried from each of its characters it would take minutes.
     * A pattern compiled before keeps its JIT, so this has a process of its own.
     */
    #[RunInSeparateProcess]
    public function testWhiteSpaceIsTakenFromTheEndsAndALongRunInsideIsReadOnce(): void
    {
        ini_set('pcre.jit', '0');
        self::assertSame(["a \u{3000}b\u{85}", "\u{A0} a \u{3000}b"], [
            Text::trimStart("\u{A0} a \u{3000}b\u{85}"),
            Text::trimEnd("\u{A0} a \u{3000}b\u{85}"),
        ]);
        $run = str_repeat(" \u{3000}", 100_000);
        self::assertSame(["a{$run}b{$run}", "{$run}a{$run}b"], [
            Text::trimStart("{$run}a{$run}b{$run}"),
            Text::trimEnd("{$run}a{$run}b{$run}"),
        ]);
        self::assertSame(['', ''], [Text::trimStart($run), Text::trimEnd($run)]);
    }

    /** @return array<string, array{string, string}> */
    public static function lowered(): array
    {
        return [
            'ASCII' => ['Af Bij', 'af bij'],
            'Latin' => ["\u{C0}\u{C9} \u{100}", "\u{E0}\u{E9} \u{101}"],
            'a sigma that ends a word' => ["\u{391}\u{3A3}", "\u{3B1}\u{3C2}"],
            'a sigma within a word' => ["\u{391}\u{3A3}\u{391}", "\u{3B1}\u{3C3}\u{3B1}"],
            'a sigma alone' => ["\u{3A3}", "\u{3C3}"],
            'a sigma before what case ignores' => ["\u{391}\u{3A3}'", "\u{3B1}\u{3C2}'"],
            'a sigma before what case ignores and a letter' => ["\u{391}\u{3A3}'\u{391}", "\u{3B1}\u{3C3}'\u{3B1}"],
            'a sigma after a mark that is cased and ignored' => ["\u{345}\u{3A3}", "\u{345}\u{3C3}"],
            'a sigma after a letter and a mark' => ["a\u{345}\u{3A3}", "a\u{345}\u{3C2}"],
            'a sigma after a Latin letter' => ["A\u{3A3}", "a\u{3C2}"],
            'two sigmas' => ["\u{391}\u{3A3}\u{3A3}", "\u{3B1}\u{3C3}\u{3C2}"],
            'sigmas in words' => ["\u{C0}\u{C9} \u{3A3}\u{391}\u{3A3}.", "\u{E0}\u{E9} \u{3C3}\u{3B1}\u{3C2}."],
            'a capital I with a dot' => ["\u{130}", "i\u{307}"],
            'the Kelvin sign' => ["\u{212A}", 'k'],
            'a capital Unicode 17 gave a small letter' => ["\u{A7CE}\u{16EA0}", "\u{A7CF}\u{16EBB}"],
            'the last that has a small letter' => ["\u{1E921}", "\u{1E943}"],
        ];
    }

    #[DataProvider('lowered')]
    public function testTextIsPutInSmallLetters(string $text, string $lowered): void
    {
        self::assertSame($lowered, Text::lower($text));
    }

    /**
     * The table follows the Unicode version of the Rust engine, which its first line names, and
     * mbstring that of its PHP: 17.0 from PHP 8.5, and 16.0 in PHP 8.4. Where mbstring is of
     * Unicode 16, the two differ by the characters Unicode 17 gave a small letter, and by nothing
     * else.
     */
    public function testEveryCharacterIsPutInSmallLettersAsMbstringDoesWhereItIsLoaded(): void
    {
        $table = file_get_contents(\dirname(__DIR__) . '/data/lower.txt');
        self::assertIsString($table);
        self::assertStringStartsWith("unicode;17.0.0\n", $table, 'the characters of a newer Unicode are named below');
        if (!\function_exists('mb_strtolower')) {
            self::assertSame("\u{A7CF}", Text::lower("\u{A7CE}"));

            return;
        }
        $differ = [];
        for ($point = 0x80; $point <= 0x10FFFF; ++$point) {
            $character = Utf8::chr($point);
            if (
                ($point < 0xD800 || $point >= 0xE000)
                && $point !== 0x3A3
                && Text::lower($character) !== mb_strtolower($character, 'UTF-8')
            ) {
                $differ[] = dechex($point);
            }
        }
        $older = mb_strtolower("\u{A7CE}", 'UTF-8') === "\u{A7CE}";
        $newer = ['a7ce', 'a7d2', 'a7d4', ...array_map(dechex(...), range(0x16EA0, 0x16EB8))];

        self::assertSame($older ? $newer : [], $differ);
    }

    /** @return array<string, array{string, ?string}> */
    public static function references(): array
    {
        return [
            'a reference' => ['B260402000000001', 'B260402000000001'],
            'none' => ['NONREF', null],
            'none in small letters' => ['notprovided', null],
            'none padded' => [' NONREF ', null],
            'none with a dotless i' => ["notprov\u{131}ded", null],
            'none with an i with a dot' => ["NOTPROV\u{130}DED", "NOTPROV\u{130}DED"],
            'more than none' => ['NONREF1', 'NONREF1'],
            'a long s' => ["\u{17F}", "\u{17F}"],
            'a ligature' => ["\u{FB00}", "\u{FB00}"],
            'blank' => [' ', null],
        ];
    }

    #[DataProvider('references')]
    public function testAPlaceholderIsNoReference(string $candidate, ?string $reference): void
    {
        self::assertSame($reference, Text::reference($candidate));
    }
}
