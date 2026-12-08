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
        self::assertSame([0x10_FFFF], Punycode::decode('dn32g'));
        self::assertSame([0xD7FF], Punycode::decode('hb9b'));
        self::assertSame([0xE000], Punycode::decode('0y0c'));
        self::assertSame([0x61, 0x7F, 0xE9], Punycode::decode("a\x7F-cja"));
    }

    public function testALongLabelIsRefusedOnlyOnceItsCodePointPassesTheLast(): void
    {
        // After 2000 letters the step to U+10FFFF is (0x10FFFF - 0x80) * 2001, past 2^31: a reader
        // of 32-bit numbers refuses it, and this one reads it, as the code point is one there is.
        $letters = str_repeat('a', 2000);
        self::assertSame([...array_fill(0, 2000, 0x61), 0x10_FFFF], Punycode::decode("{$letters}-x027703p"));
        // The same step one code point further names U+110000, which is none.
        self::assertNull(Punycode::decode("{$letters}-3n47703p"));
    }

    /**
     * The samples of RFC 3492, section 7.1, with what each spells.
     *
     * @return iterable<string, array{string, string}>
     */
    public static function samples(): iterable
    {
        yield 'Arabic (Egyptian)' => [
            'egbpdaj6bu4bxfgehfvwxn',
            "\u{644}\u{64A}\u{647}\u{645}\u{627}\u{628}\u{62A}\u{643}\u{644}\u{645}\u{648}\u{634}\u{639}\u{631}\u{628}"
                . "\u{64A}\u{61F}",
        ];
        yield 'Chinese (simplified)' => [
            'ihqwcrb4cv8a8dqg056pqjye',
            "\u{4ED6}\u{4EEC}\u{4E3A}\u{4EC0}\u{4E48}\u{4E0D}\u{8BF4}\u{4E2D}\u{6587}",
        ];
        yield 'Chinese (traditional)' => [
            'ihqwctvzc91f659drss3x8bo0yb',
            "\u{4ED6}\u{5011}\u{7232}\u{4EC0}\u{9EBD}\u{4E0D}\u{8AAA}\u{4E2D}\u{6587}",
        ];
        yield 'Czech' => ['Proprostnemluvesky-uyb24dma41a', "Pro\u{10D}prost\u{11B}nemluv\u{ED}\u{10D}esky"];
        yield 'Hebrew' => [
            '4dbcagdahymbxekheh6e0a7fei0b',
            "\u{5DC}\u{5DE}\u{5D4}\u{5D4}\u{5DD}\u{5E4}\u{5E9}\u{5D5}\u{5D8}\u{5DC}\u{5D0}\u{5DE}\u{5D3}\u{5D1}\u{5E8}"
                . "\u{5D9}\u{5DD}\u{5E2}\u{5D1}\u{5E8}\u{5D9}\u{5EA}",
        ];
        yield 'Hindi (Devanagari)' => [
            'i1baa7eci9glrd9b2ae1bj0hfcgg6iyaf8o0a1dig0cd',
            "\u{92F}\u{939}\u{932}\u{94B}\u{917}\u{939}\u{93F}\u{928}\u{94D}\u{926}\u{940}\u{915}\u{94D}\u{92F}\u{94B}"
                . "\u{902}\u{928}\u{939}\u{940}\u{902}\u{92C}\u{94B}\u{932}\u{938}\u{915}\u{924}\u{947}\u{939}\u{948}"
                . "\u{902}",
        ];
        yield 'Japanese (kanji and hiragana)' => [
            'n8jok5ay5dzabd5bym9f0cm5685rrjetr6pdxa',
            "\u{306A}\u{305C}\u{307F}\u{3093}\u{306A}\u{65E5}\u{672C}\u{8A9E}\u{3092}\u{8A71}\u{3057}\u{3066}\u{304F}"
                . "\u{308C}\u{306A}\u{3044}\u{306E}\u{304B}",
        ];
        yield 'Korean (Hangul syllables)' => [
            '989aomsvi5e83db1d2a355cv1e0vak1dwrv93d5xbh15a0dt30a5jpsd879ccm6fea98c',
            "\u{C138}\u{ACC4}\u{C758}\u{BAA8}\u{B4E0}\u{C0AC}\u{B78C}\u{B4E4}\u{C774}\u{D55C}\u{AD6D}\u{C5B4}\u{B97C}"
                . "\u{C774}\u{D574}\u{D55C}\u{B2E4}\u{BA74}\u{C5BC}\u{B9C8}\u{B098}\u{C88B}\u{C744}\u{AE4C}",
        ];
        yield 'Russian (Cyrillic)' => [
            'b1abfaaepdrnnbgefbadotcwatmq2g4l',
            "\u{43F}\u{43E}\u{447}\u{435}\u{43C}\u{443}\u{436}\u{435}\u{43E}\u{43D}\u{438}\u{43D}\u{435}\u{433}\u{43E}"
                . "\u{432}\u{43E}\u{440}\u{44F}\u{442}\u{43F}\u{43E}\u{440}\u{443}\u{441}\u{441}\u{43A}\u{438}",
        ];
        yield 'Spanish' => [
            'PorqunopuedensimplementehablarenEspaol-fmd56a',
            "Porqu\u{E9}nopuedensimplementehablarenEspa\u{F1}ol",
        ];
        yield 'Vietnamese' => [
            'TisaohkhngthchnitingVit-kjcr8268qyxafd2f1b9g',
            "T\u{1EA1}isaoh\u{1ECD}kh\u{F4}ngth\u{1EC3}ch\u{1EC9}n\u{F3}iti\u{1EBF}ngVi\u{1EC7}t",
        ];
        yield 'Japanese with Latin and digits' => [
            '3B-ww4c5e180e575a65lsy2b',
            "3\u{5E74}B\u{7D44}\u{91D1}\u{516B}\u{5148}\u{751F}",
        ];
        yield 'Japanese with hyphens' => [
            '-with-SUPER-MONKEYS-pc58ag80a8qai00g7n9n',
            "\u{5B89}\u{5BA4}\u{5948}\u{7F8E}\u{6075}-with-SUPER-MONKEYS",
        ];
        yield 'Japanese with a doubled hyphen' => [
            'Hello-Another-Way--fc4qua05auwb3674vfr0b',
            "Hello-Another-Way-\u{305D}\u{308C}\u{305E}\u{308C}\u{306E}\u{5834}\u{6240}",
        ];
        yield 'Japanese after a digit' => [
            '2-u9tlzr9756bt3uc0v',
            "\u{3072}\u{3068}\u{3064}\u{5C4B}\u{6839}\u{306E}\u{4E0B}2",
        ];
        yield 'Japanese after Latin' => [
            'MajiKoi5-783gue6qz075azm5e',
            "Maji\u{3067}Koi\u{3059}\u{308B}5\u{79D2}\u{524D}",
        ];
        yield 'Japanese after a hyphen' => [
            'de-jg4avhby1noc0d',
            "\u{30D1}\u{30D5}\u{30A3}\u{30FC}de\u{30EB}\u{30F3}\u{30D0}",
        ];
        yield 'Japanese alone' => ['d9juau41awczczp', "\u{305D}\u{306E}\u{30B9}\u{30D4}\u{30FC}\u{30C9}\u{3067}"];
        // Two whose distances are scaled down by a step more or less where the bound is moved.
        yield 'two astral code points' => ['gy0l906v', "\u{335DD}\u{28E96}"];
        yield 'private use among Latin' => ['fg-eh0mw7cp8ukwazn', "f\u{EB61}\u{F486}\u{F549}\u{F508}g\u{E9B3}"];
        yield 'ASCII alone' => ['-> $1.00 <--', "-> \u{24}1.00 <-"];
    }

    #[DataProvider('samples')]
    public function testEverySampleOfTheRfcDecodesToWhatItSpells(string $text, string $spelt): void
    {
        self::assertSame(array_map(mb_ord(...), mb_str_split($spelt)), Punycode::decode($text));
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
