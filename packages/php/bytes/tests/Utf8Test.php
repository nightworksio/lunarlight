<?php

declare(strict_types=1);

namespace Lunarlight\Bytes\Tests;

use Lunarlight\Bytes\PcreFailed;
use Lunarlight\Bytes\Utf8;
use PHPUnit\Framework\TestCase;

final class Utf8Test extends TestCase
{
    public function testTextIsToldFromBytes(): void
    {
        foreach (['', 'a', 'é', "\u{FFFD}", "\u{10FFFF}", "a\0b"] as $text) {
            self::assertTrue(Utf8::is($text), bin2hex($text));
            self::assertSame($text, Utf8::lossy($text), bin2hex($text));
        }
        foreach (["\xC3", "\xFF", "a\x80", "\xED\xA0\x80", "\xC0\xAF", "\xF4\x90\x80\x80"] as $bytes) {
            self::assertFalse(Utf8::is($bytes), bin2hex($bytes));
        }
    }

    /** One U+FFFD for each piece that could have begun a character, as Rust and a `TextDecoder` read it. */
    public function testEachPieceThatIsNoTextIsOneReplacement(): void
    {
        $r = Utf8::REPLACEMENT;
        foreach ([
            "a\xFFb" => "a{$r}b",
            "\xFF\xFE" => "{$r}{$r}",
            "a\xFFb\xE2\x82\xC0" => "a{$r}b{$r}{$r}",
            "\xE2\x82" => $r,
            "\xE2\x82\xAC" => '€',
            "\xE2\x82a" => "{$r}a",
            "\xF0\x9F\x98" => $r,
            "\xF0\x9F\x98\x80" => "\u{1F600}",
            "\xF0\x9Fa" => "{$r}a",
            "\xF0a" => "{$r}a",
            "\xC3" => $r,
            "\xC3\xA9\xC3" => "é{$r}",
            "\x80\x80" => "{$r}{$r}",
            "\xC0\xAF" => "{$r}{$r}",
            "\xC1\xBF" => "{$r}{$r}",
            "\xE0\x80\x80" => "{$r}{$r}{$r}",
            "\xE0\xA0" => $r,
            "\xE0\x9F\x80" => "{$r}{$r}{$r}",
            "\xED\xA0\x80" => "{$r}{$r}{$r}",
            "\xED\x9F" => $r,
            "\xED\x9F\xBF" => "\u{D7FF}",
            "\xEE\x80" => $r,
            "\xEF\xBF\xBD" => $r,
            "\xF0\x80\x80\x80" => "{$r}{$r}{$r}{$r}",
            "\xF0\x90" => $r,
            "\xF0\x90\x80" => $r,
            "\xF1\x80" => $r,
            "\xF3\x80\x80" => $r,
            "\xF4\x8F\xBF\xBF" => "\u{10FFFF}",
            "\xF4\x8F\xBF" => $r,
            "\xF4\x8F" => $r,
            "\xF4\x90\x80\x80" => "{$r}{$r}{$r}{$r}",
            "\xF5\x80\x80\x80" => "{$r}{$r}{$r}{$r}",
            "\xF8\x88\x80\x80\x80" => "{$r}{$r}{$r}{$r}{$r}",
            "a\xC3\xA9\xFFz" => "aé{$r}z",
        ] as $bytes => $text) {
            self::assertSame($text, Utf8::lossy($bytes), bin2hex($bytes));
        }
    }

    public function testACharacterHasACodePoint(): void
    {
        foreach ([
            0x00,
            0x41,
            0x7F,
            0x80,
            0xE9,
            0x7FF,
            0x800,
            0x20AC,
            0xFFFD,
            0xFFFF,
            0x10000,
            0x1F600,
            0x10FFFF,
        ] as $point) {
            self::assertSame($point, Utf8::ord(mb_chr($point, 'UTF-8')), dechex($point));
        }
    }

    public function testACodePointIsWrittenAsItsCharacter(): void
    {
        foreach ([
            0 => "\0",
            0x7F => "\x7F",
            0x80 => "\u{80}",
            0x7FF => "\u{7FF}",
            0x800 => "\u{800}",
            0xFFFF => "\u{FFFF}",
            0x10000 => "\u{10000}",
            0x1F469 => "\u{1F469}",
            0x10FFFF => "\u{10FFFF}",
        ] as $point => $character) {
            self::assertSame($character, Utf8::chr($point), dechex($point));
            self::assertSame($point, Utf8::ord($character));
        }
        self::assertSame("\xED\xA0\x80", Utf8::chr(0xD800));
    }

    public function testTheBytesThatAreUtf8AreCountedToTheFirstPieceThatIsNone(): void
    {
        foreach ([
            ['', 0], ['abc', 3], ["\u{E9}\u{FFFD}", 5], ["\xEF\xBFa", 0], ["a\xEF\xBF", 1], ["\u{E9}\xC3\xC3\xA9", 2],
            ["ab\xFF\u{E9}", 2], ["\xF0\x9F\x98", 0], ["\xED\xA0\x80", 0],
        ] as [$bytes, $valid]) {
            self::assertSame($valid, Utf8::validUpTo($bytes), bin2hex($bytes));
        }
        $long = str_repeat("\u{E9}a", 1_000_000);
        self::assertSame(\strlen($long), Utf8::validUpTo("{$long}\xFF"));
    }

    /** A pattern that stepped over every character in one attempt would give up here. */
    public function testTheFirstCharactersAreUnicodeScalarValues(): void
    {
        self::assertSame('é€', Utf8::first("é€\u{1F600}b", 2));
        self::assertSame("é€\u{1F600}b", Utf8::first("é€\u{1F600}b", 4));
        self::assertSame("é€\u{1F600}b", Utf8::first("é€\u{1F600}b", 5));
        self::assertSame('', Utf8::first('abc', 0));
        self::assertSame('', Utf8::first('', 3));
        self::assertSame('abc', Utf8::first('abc', PHP_INT_MAX));
        self::assertSame('ab', Utf8::first('ab' . str_repeat('c', 1_000_000), 2));
    }

    public function testATextHoweverLongIsRead(): void
    {
        $long = str_repeat("\u{E9}a", 1_000_000);
        self::assertSame("{$long}\u{FFFD}{$long}", Utf8::lossy("{$long}\xFF{$long}"));
    }

    public function testWhatPcreGivesUpOnIsNotReadAsNothing(): void
    {
        $jit = ini_set('pcre.jit', '0');
        $limit = ini_set('pcre.backtrack_limit', '1');
        try {
            Utf8::lossy("\xFFsecret");
            self::fail('PCRE read it within one step');
        } catch (PcreFailed $failed) {
            self::assertSame('PCRE gave up on a text: Backtrack limit exhausted', $failed->getMessage());
        } finally {
            ini_set('pcre.jit', (string) $jit);
            ini_set('pcre.backtrack_limit', (string) $limit);
        }
    }
}
