<?php

declare(strict_types=1);

namespace Lunarlight\Locale\Tests;

use Lunarlight\Locale\Fault;
use Lunarlight\Locale\Spelling;
use Lunarlight\Locale\Tag;
use Lunarlight\Locale\TagError;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class SpellingTest extends TestCase
{
    /** @return iterable<array{Spelling, string, string}> */
    public static function spelled(): iterable
    {
        yield [Spelling::Underscored, 'pt-BR', 'pt_BR'];
        yield [Spelling::Underscored, 'zh-Hant-TW', 'zh_Hant_TW'];
        yield [Spelling::Underscored, 'x-klingon', 'x_klingon'];
        yield [Spelling::Underscored, 'i-klingon', 'i_klingon'];
        yield [Spelling::Underscored, 'de-1996-u-co-phonebk', 'de_1996_u_co_phonebk'];
        yield [Spelling::Posix, 'pt-BR', 'pt_BR'];
        yield [Spelling::Posix, 'es-419', 'es_419'];
        yield [Spelling::Posix, 'nl', 'nl'];
        yield [Spelling::Posix, 'sr-Latn', 'sr@latin'];
        yield [Spelling::Posix, 'sr-Cyrl-RS', 'sr_RS@cyrillic'];
        yield [Spelling::Posix, 'ks-Deva-IN', 'ks_IN@devanagari'];
        yield [Spelling::Posix, 'ku-Arab', 'ku@arabic'];
        yield [Spelling::Posix, 'ca-valencia', 'ca@valencia'];
        yield [Spelling::Posix, 'ca-ES-valencia', 'ca_ES@valencia'];
        yield [Spelling::Posix, 'de-1996', 'de@1996'];
        yield [Spelling::Android, 'ro', 'ro'];
        yield [Spelling::Android, 'pt-BR', 'pt-rBR'];
        yield [Spelling::Android, 'fil-PH', 'fil-rPH'];
        yield [Spelling::Android, 'es-419', 'b+es+419'];
        yield [Spelling::Android, 'sr-Latn', 'b+sr+Latn'];
        yield [Spelling::Android, 'sr-Latn-RS', 'b+sr+Latn+RS'];
        yield [Spelling::Android, 'de-CH-1901', 'b+de+CH+1901'];
        yield [Spelling::Android, 'de-1996', 'b+de+1996'];
        yield [Spelling::Android, 'sr-Latn-RS-ekavsk', 'b+sr+Latn+RS+ekavsk'];
        yield [Spelling::Android, 'car', 'b+car'];
        yield [Spelling::Android, 'car-VE', 'b+car+VE'];
    }

    #[DataProvider('spelled')]
    public function testALanguageIsSpelledAsItsSystemDoesAndReadBack(
        Spelling $spelling,
        string $tag,
        string $text,
    ): void {
        self::assertSame($text, $spelling->write(Tag::parse($tag)));
        self::assertEquals(Tag::parse($tag), $spelling->read($text));
    }

    /** @return iterable<array{Spelling, string, string, string}> */
    public static function read(): iterable
    {
        yield [Spelling::Posix, 'SR_rs@LATIN', 'sr-Latn-RS', 'sr_RS@latin'];
        yield [Spelling::Posix, 'pt_BR.UTF-8', 'pt-BR', 'pt_BR'];
        yield [Spelling::Posix, 'pt_BR.utf8', 'pt-BR', 'pt_BR'];
        yield [Spelling::Posix, 'sr_RS.UTF-8@latin', 'sr-Latn-RS', 'sr_RS@latin'];
        yield [Spelling::Posix, 'nl.U_T_F_8', 'nl', 'nl'];
        yield [Spelling::Android, 'PT-Rbr', 'pt-BR', 'pt-rBR'];
        yield [Spelling::Android, 'b+pt+BR', 'pt-BR', 'pt-rBR'];
        yield [Spelling::Android, 'B+SR+latn', 'sr-Latn', 'b+sr+Latn'];
        yield [Spelling::Underscored, 'ZH_hant_tw', 'zh-Hant-TW', 'zh_Hant_TW'];
    }

    #[DataProvider('read')]
    public function testASecondFormIsReadAndTheFirstWritten(
        Spelling $spelling,
        string $text,
        string $tag,
        string $written,
    ): void {
        $read = $spelling->read($text);
        self::assertSame($tag, (string) $read);
        self::assertSame($written, $spelling->write($read));
    }

    /** @return iterable<array{Spelling, string, Fault, string}> */
    public static function unread(): iterable
    {
        $posix = [
            'de_DE.ISO-8859-1' => 'ISO-8859-1', 'ja_JP.eucJP' => 'eucJP', 'nl.utf' => 'utf', 'nl.utf88' => 'utf88',
            'nl.UTF-8.x' => 'UTF-8.x', 'de_DE@euro' => 'euro', 'sr@ijekavianlatin' => 'ijekavianlatin',
            'sr@Latn' => 'Latn', 'C' => 'C', 'C.UTF-8' => 'C', 'POSIX' => 'POSIX', 'zh@hakka' => 'zh-hakka',
            'art@lojban' => 'art-lojban',
        ];
        foreach ($posix as $text => $part) {
            yield [Spelling::Posix, $text, Fault::Unspellable, $part];
        }
        $posix = [
            'pt_BR.' => '', 'pt_BR.@latin' => '', '' => '', '@latin' => '', 'c' => 'c', 'abcd' => 'abcd',
            'n1' => 'n1', 'pt-BR' => 'pt-BR', 'pt_BRA' => 'BRA', 'zh_Hant_TW' => 'Hant_TW', 'sr@' => '',
            'sr@latin@x' => 'latin@x', 'sr@lat-in' => 'lat-in',
        ];
        foreach ($posix as $text => $subtag) {
            yield [Spelling::Posix, $text, Fault::Malformed, $subtag];
        }
        $android = [
            'car' => 'car', 'CAR-rVE' => 'CAR', 'p' => 'p', 'abcd' => 'abcd', 'pt-BR' => 'BR', 'pt-rB' => 'rB',
            'pt-rBRA' => 'rBRA', 'pt-r12' => 'r12', 'es-r419' => 'r419', 'pt-rBR-x' => 'rBR-x', 'pt-' => '',
            'b+pt-BR' => 'pt-BR', 'b+' => '', 'pt-xrBR' => 'xrBR', "pt-rBR\n" => "rBR\n",
        ];
        foreach ($android as $text => $subtag) {
            yield [Spelling::Android, $text, Fault::Malformed, $subtag];
        }
        $android = [
            'b+zh+yue' => 'yue', 'b+i+klingon' => 'i-klingon', 'b+de+1996+fonipa' => 'fonipa',
            'b+en+u+ca+buddhist' => 'u-ca-buddhist',
        ];
        foreach ($android as $text => $part) {
            yield [Spelling::Android, $text, Fault::Unspellable, $part];
        }
        yield [Spelling::Underscored, 'pt_BR-x', Fault::Malformed, 'BR-x'];
        yield [Spelling::Underscored, 'pt__BR', Fault::Malformed, ''];
        foreach (Spelling::cases() as $spelling) {
            yield [$spelling, 'auth.php', Fault::Malformed, $spelling === Spelling::Posix ? 'auth' : 'auth.php'];
        }
    }

    #[DataProvider('unread')]
    public function testANameWithNoTagIsRefusedWithThePartThatHasNone(
        Spelling $spelling,
        string $text,
        Fault $fault,
        string $part,
    ): void {
        try {
            $spelling->read($text);
            self::fail('it is read');
        } catch (TagError $error) {
            self::assertSame([$fault, $part], [$error->fault, $error->subtag]);
        }
    }

    /** @return iterable<array{Spelling, string, string}> */
    public static function unwritten(): iterable
    {
        $posix = [
            'zh-Hant-TW' => 'Hant', 'sr-Latn-ekavsk' => 'ekavsk', 'de-1996-fonipa' => 'fonipa',
            'de-u-co-phonebk' => 'u-co-phonebk', 'en-x-ours' => 'x-ours', 'x-klingon' => 'x-klingon',
            'i-klingon' => 'i-klingon', 'zh-yue-HK' => 'yue', 'abcde' => 'abcde', 'xx-latin' => 'latin',
            'xx-cyrillic' => 'cyrillic', 'xx-arabic' => 'arabic',
            // The first part with no place is named, in the order the tag has them.
            'zh-yue-1996-fonipa' => 'yue', 'de-1996-fonipa-u-co-phonebk' => 'fonipa',
            'de-u-co-phonebk-x-ours' => 'u-co-phonebk',
        ];
        foreach ($posix as $tag => $part) {
            yield [Spelling::Posix, $tag, $part];
        }
        $android = [
            'zh-yue' => 'yue', 'abcde-DE' => 'abcde', 'sl-rozaj-biske' => 'biske', 'en-US-x-twain' => 'x-twain',
            'x-ours' => 'x-ours', 'en-GB-oed' => 'en-GB-oed',
        ];
        foreach ($android as $tag => $part) {
            yield [Spelling::Android, $tag, $part];
        }
    }

    #[DataProvider('unwritten')]
    public function testATagWithAPartTheSystemHasNoPlaceForIsNotWritten(
        Spelling $spelling,
        string $tag,
        string $part,
    ): void {
        try {
            $spelling->write(Tag::parse($tag));
            self::fail('it is written');
        } catch (TagError $error) {
            self::assertSame([Fault::Unspellable, $part], [$error->fault, $error->subtag]);
            self::assertSame(
                json_encode($part, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES)
                    . ' cannot be said both in a language tag and in that spelling',
                $error->getMessage(),
            );
        }
    }

    public function testALongTextIsRefusedBeforeItIsRead(): void
    {
        $longest = 'b+' . str_repeat('a', Tag::MOST_BYTES - 2);
        try {
            Spelling::Android->read($longest);
            self::fail('it is read');
        } catch (TagError $error) {
            self::assertSame(Fault::Malformed, $error->fault);
        }
        foreach (Spelling::cases() as $spelling) {
            try {
                $spelling->read("{$longest}a");
                self::fail('it is read');
            } catch (TagError $error) {
                self::assertSame([Fault::TooLong, null], [$error->fault, $error->subtag]);
            }
        }
    }

    public function testBytesThatAreNoTextAreRefusedAsThatOnceTheyAreShortEnough(): void
    {
        foreach (Spelling::cases() as $spelling) {
            $refused = [
                "pt_\xFFBR" => Fault::NotUtf8,
                str_repeat("\xFF", Tag::MOST_BYTES) => Fault::NotUtf8,
                str_repeat("\xFF", Tag::MOST_BYTES + 1) => Fault::TooLong,
            ];
            foreach ($refused as $bytes => $fault) {
                try {
                    $spelling->read($bytes);
                    self::fail('it is read');
                } catch (TagError $error) {
                    self::assertSame([$fault, null], [$error->fault, $error->subtag]);
                }
            }
        }
    }

    /**
     * Every text of up to four characters from an alphabet that has each separator of every
     * system: whatever is read is written and read back as the same tag.
     */
    public function testWhateverIsReadComesBack(): void
    {
        $texts = [''];
        $longest = [''];
        for ($length = 0; $length < 4; ++$length) {
            $longest = array_merge(...array_map(
                static fn(string $text): array => array_map(
                    static fn(string $character): string => $text . $character,
                    ['a', 'B', 'r', 'c', '1', '_', '-', '+', '@', '.'],
                ),
                $longest,
            ));
            $texts = [...$texts, ...$longest];
        }
        $read = 0;
        foreach ($texts as $text) {
            foreach (Spelling::cases() as $spelling) {
                try {
                    $tag = $spelling->read($text);
                } catch (TagError) {
                    continue;
                }
                self::assertEquals($tag, $spelling->read($spelling->write($tag)), "{$spelling->name} {$text}");
                ++$read;
            }
        }
        self::assertGreaterThan(100, $read);
    }

    /** Each tag of the shapes a system may hold, and of those it may not: whatever is written is read back. */
    public function testWhateverIsWrittenComesBack(): void
    {
        $rest = ['', '-Latn', '-Hant', '-BE', '-419', '-Cyrl-RS', '-1996', '-valencia', '-latin', '-ES-valencia',
            '-Latn-1996', '-1996-fonipa', '-u-ca-buddhist', '-x-ours', '-yue'];
        $written = 0;
        foreach (['nl', 'fil', 'car', 'abcde'] as $language) {
            foreach ($rest as $after) {
                try {
                    $tag = Tag::parse($language . $after);
                } catch (TagError) {
                    continue;
                }
                foreach (Spelling::cases() as $spelling) {
                    try {
                        $text = $spelling->write($tag);
                    } catch (TagError) {
                        continue;
                    }
                    self::assertEquals($tag, $spelling->read($text), $text);
                    ++$written;
                }
            }
        }
        self::assertGreaterThan(60, $written);
    }
}
