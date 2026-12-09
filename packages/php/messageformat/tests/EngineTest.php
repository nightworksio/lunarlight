<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Tests;

use IntlChar;
use Lunarlight\Locale\Tag;
use Lunarlight\MessageFormat\Formatter;
use Lunarlight\MessageFormat\Internal\Builtin;
use Lunarlight\MessageFormat\Internal\Call;
use Lunarlight\MessageFormat\Internal\Nfc;
use Lunarlight\MessageFormat\Message;
use Lunarlight\MessageFormat\Unreadable;
use Normalizer;
use PHPUnit\Framework\TestCase;

/** The corners of reading and writing a message that the vectors pass by. */
final class EngineTest extends TestCase
{
    public function testHangulIsPutTogetherAndTakenApartByArithmetic(): void
    {
        self::assertSame("\u{D55C}", Nfc::normal("\u{1112}\u{1161}\u{11AB}"));
        self::assertSame("\u{D55C}", Nfc::normal("\u{D558}\u{11AB}"));
        self::assertSame("\u{D55C}", Nfc::normal("\u{D55C}"));
        self::assertSame("\u{AC00}\u{11A7}", Nfc::normal("\u{AC00}\u{11A7}"));
        self::assertSame("\u{1E09}", Nfc::normal("c\u{327}\u{301}"));
        self::assertSame("\u{1E09}", Nfc::normal("\u{107}\u{327}"));
        self::assertSame("\u{301}a", Nfc::normal("\u{301}a"));
        self::assertSame('plain', Nfc::normal('plain'));
        // Only a leading consonant of the 19 and a vowel of the 21 put a syllable together.
        self::assertSame("a\u{1161}", Nfc::normal("a\u{1161}"));
        self::assertSame("\u{1113}\u{1161}", Nfc::normal("\u{1113}\u{1161}"));
        self::assertSame("\u{1112}\u{1176}", Nfc::normal("\u{1112}\u{1176}"));
    }

    public function testACharacterOfEveryWidthIsWrittenBack(): void
    {
        $text = "\u{7F}\u{80}\u{7FF}\u{800}\u{FFFF}\u{10000}\u{1F600}\u{10FFFF}";
        self::assertSame($text, Nfc::normal($text));
    }

    /**
     * The data is ICU's, which `data/regenerate.php` writes it from, and the extension's is
     * ICU4X's, of the same Unicode. Where ext-intl is loaded, its ICU is asked too.
     */
    public function testTheOneFormIsIcus(): void
    {
        $forms = [
            "\u{1E9B}\u{323}" => "\u{1E9B}\u{323}",
            "a\u{30A}\u{301}\u{327}" => "\u{1FB}\u{327}",
            "\u{FB2C}\u{5B9}" => "\u{5E9}\u{5B9}\u{5BC}\u{5C1}",
            "\u{F73}\u{F75}" => "\u{F71}\u{F71}\u{F72}\u{F74}",
            "\u{2126}\u{212B}" => "\u{3A9}\u{C5}",
            "\u{1100}\u{1161}\u{11A8}\u{1100}" => "\u{AC01}\u{1100}",
            "e\u{301}\u{316}" => "\u{E9}\u{316}",
        ];
        foreach ($forms as $text => $normal) {
            self::assertSame($normal, Nfc::normal($text));
        }
        if (\extension_loaded('intl')) {
            for ($point = 0xA0; $point < 0x3000; $point += 7) {
                $text = IntlChar::chr($point) . "\u{301}\u{316}";
                self::assertSame(Normalizer::normalize($text, Normalizer::FORM_C), Nfc::normal($text), bin2hex($text));
            }
        }
        $unicode = explode(';', explode("\n", (string) file_get_contents(\dirname(__DIR__) . '/data/nfc.txt'))[0]);
        self::assertSame(['unicode', '17.0'], $unicode);
    }

    public function testEveryFunctionMf2HasHereIsAnsweredWithoutTheApplication(): void
    {
        $call = new Call(Tag::parse('en'), null, [], []);
        $asked = [];
        $others = static function (string $name) use (&$asked): null {
            $asked[] = $name;

            return null;
        };
        $own = ['string', 'number', 'integer', 'offset', 'percent', 'icu:list', 'date', 'time', 'datetime'];
        foreach ($own as $name) {
            self::assertNotSame('unknown_function', Builtin::call($name, $call, $others), $name);
        }
        self::assertSame('unknown_function', Builtin::call('x:y', $call, $others));
        self::assertSame(['x:y'], $asked);
    }

    public function testMf1StylesAreWhatTheyAsk(): void
    {
        $message = Message::parse(
            '{a, number, integer } {b, number, percent} {c, date, short} {d, date, long} {e, date, full} {f, time} {g, '
                . 'time, short} {h, spellout, {x}} {i, number, \'{\'0}',
            'mf1',
        );
        $kinds = array_map(static fn(array $argument): array => $argument['kinds'], $message->arguments());
        self::assertSame([
            'a' => ['number'], 'b' => ['number'], 'c' => ['date_time'], 'd' => ['date_time'], 'e' => ['date_time'],
            'f' => ['date_time'], 'g' => ['date_time'], 'h' => ['number'], 'i' => ['number'],
        ], $kinds);
        if (!Formatter::localizes()) {
            $formatted = new Formatter('en')->format(Message::parse('{d, date}', 'mf1'), ['d' => 0]);
            self::assertSame([['end' => 9, 'kind' => 'unsupported_operation', 'start' => 0]], $formatted->errors());
        }
    }

    public function testMf1TextIsQuotedByApostrophes(): void
    {
        $formatter = new Formatter('en');
        self::assertSame("{a'b} it's", (string) $formatter->format(Message::parse("'{a''b}' it's", 'mf1')));
        self::assertSame('{x} ', (string) $formatter->format(Message::parse("'{x} ", 'mf1')));
    }

    public function testMf1MessagesAreReadWithin32OfEachOther(): void
    {
        $nested = static fn(int $depth): string => str_repeat('{a, select, other {', $depth) . 'x'
            . str_repeat('}}', $depth);
        self::assertSame(
            'x',
            (string) new Formatter('en')->format(Message::parse($nested(Message::MOST_DEPTH), 'mf1'), ['a' => 'b']),
        );
        try {
            Message::parse($nested(Message::MOST_DEPTH + 1), 'mf1');
            self::fail('the message was read');
        } catch (Unreadable $unreadable) {
            self::assertSame('too_deep', $unreadable->errors[0]['kind']);
        }
    }

    public function testAValueIsUsedUntilTheValuesAreTooLong(): void
    {
        $long = str_repeat('a', Formatter::MOST_BYTES);
        $formatted = new Formatter('en', false)->format(Message::parse('{$a}{$a}{$a}'), ['a' => $long]);
        self::assertSame($long . $long . '{$a}', (string) $formatted);
        self::assertSame([['end' => 12, 'kind' => 'too_long', 'start' => 8]], $formatted->errors());
    }
}
