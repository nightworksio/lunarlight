<?php

declare(strict_types=1);

namespace Lunarlight\Codegen\Tests;

use Lunarlight\Codegen\Casing;
use Lunarlight\Codegen\Indent;
use Lunarlight\Codegen\Language;
use Lunarlight\Codegen\Place;
use Lunarlight\Codegen\Quote;
use Lunarlight\Codegen\Style;
use Lunarlight\Codegen\Writer;
use PHPUnit\Framework\TestCase;
use ValueError;

/** What the vectors do not ask of the package: PHP reading its own literals back, and what it refuses. */
final class CodegenTest extends TestCase
{
    /** The pieces a random text is made of: quotes, escapes, interpolation, controls and the invisible. */
    private const array PIECES = [
        'a', 'Z', ' ', '"', "'", '\\', '$', '{', '}', '#', '`', '?>', '*/', "\n", "\r", "\t", "\0", '0', '7', 'x',
        'u', "\u{1b}", "\u{7f}", "\u{85}", "\u{a0}", "\u{ad}", "\u{2028}", "\u{202e}", "\u{200b}", "\u{feff}",
        "\u{e9}", "\u{1f600}", "\u{e0041}",
    ];

    /**
     * PHP's own parser is the judge: each literal is evaluated, and what it evaluates to is held to
     * the text. The texts are made here, from the pieces above, and nothing else is evaluated.
     */
    public function testAPhpLiteralReadsBackInPhpAsItsText(): void
    {
        mt_srand(0x5AFE);
        for ($tried = 0; $tried < 2_000; ++$tried) {
            $text = self::random();
            foreach ([Quote::Single, Quote::Double] as $quote) {
                foreach ([false, true] as $ascii) {
                    $literal = Language::Php->literal($text, new Style($quote, $ascii));
                    self::assertSame($text, eval("return {$literal};"), $literal);
                    self::assertDoesNotMatchRegularExpression(
                        '/[\x{0}-\x{8}\x{b}-\x{1f}\x{7f}-\x{9f}\x{2028}\x{202e}]/u',
                        $literal,
                    );
                }
            }
        }
    }

    /**
     * A comment or a doc that `?>` or `*` and `/` ended early would leave the rest of the text as
     * code or output; evaluated, the file still returns what its last line says. The texts are made
     * here, and nothing else is evaluated.
     */
    public function testAPhpCommentAndDocNeverEndThePhpCode(): void
    {
        mt_srand(0xC0DE);
        for ($tried = 0; $tried < 500; ++$tried) {
            $text = self::random();
            $writer = (new Writer(Language::Php))->comment($text)->doc($text);
            $code = "<?php\n{$writer->text()}return 1;\n";
            self::assertSame(1, eval('?>' . $code), $code);
        }
    }

    public function testTextThatIsNotUtf8IsRefused(): void
    {
        $refusals = [
            static fn(): string => Language::Rust->literal("a\xFF"),
            static fn(): Writer => (new Writer(Language::Rust))->doc("\xC0"),
            static fn(): Writer => (new Writer(Language::Python))->doc("a\n\xC0"),
            static fn(): Writer => (new Writer(Language::Php))->comment("\xE1\x80"),
        ];
        foreach ($refusals as $refusal) {
            try {
                $refusal();
                self::fail('it was written');
            } catch (ValueError $error) {
                self::assertSame('the text is not UTF-8', $error->getMessage());
            }
        }
        // A name reads bytes, and any byte beyond ASCII parts two words.
        self::assertSame(['a', 'b'], Casing::words("a\xFFb"));
        self::assertNull(Language::Rust->identifier("\xFF_\xFF", Casing::Snake, Place::Variable));
    }

    public function testAnIndentIsZeroTo255SpacesOrATab(): void
    {
        self::assertSame('', Indent::spaces(0)->level());
        self::assertSame(str_repeat(' ', 255), Indent::spaces(255)->level());
        self::assertSame("\t", Indent::tab()->level());
        self::assertNull(Indent::tab()->spaces);
        foreach ([-1, 256] as $spaces) {
            try {
                Indent::spaces($spaces);
                self::fail("{$spaces} spaces were taken");
            } catch (ValueError $error) {
                self::assertSame("an indent is 0 to 255 spaces, not {$spaces}", $error->getMessage());
            }
        }
        self::assertSame(4, Language::Rust->indent()->spaces);
        self::assertSame(2, Language::TypeScript->indent()->spaces);
        self::assertSame(4, Language::Php->indent()->spaces);
        self::assertSame(4, Language::Python->indent()->spaces);
    }

    public function testAWriterSaysHowDeepItIs(): void
    {
        $writer = new Writer(Language::Rust);
        self::assertSame(0, $writer->dedent()->depth());
        self::assertSame(2, $writer->indent()->open('{')->depth());
        self::assertSame(1, $writer->close('}')->depth());
        self::assertSame("    {\n    }\n", $writer->text());
    }

    public function testEachReservedListIsInTheOrderOfItsBytesAndNamesAWordOnce(): void
    {
        $counts = [
            'rust' => [53, 53, 53, 53],
            'typescript' => [58, 48, 48, 3],
            'php' => [96, 79, 1, 1],
            'python' => [36, 36, 36, 36],
        ];
        foreach (Language::cases() as $language) {
            foreach (Place::cases() as $at => $place) {
                $words = $language->reserved($place);
                $sorted = $words;
                sort($sorted, SORT_STRING);
                self::assertSame($sorted, $words);
                self::assertSame(array_values(array_unique($words)), $words);
                self::assertCount($counts[$language->value][$at], $words, "{$language->value} {$place->value}");
            }
        }
    }

    public function testASnakeCasedNameSplitsBackIntoItsWords(): void
    {
        mt_srand(0x0C0D);
        $pieces = ['a', 'B', 'c', 'D', '1', '2', '_', '-', ' ', '.', "\u{e9}", 'HTTP', 'Server', 'id', 'x9'];
        for ($tried = 0; $tried < 2_000; ++$tried) {
            $text = self::random($pieces);
            $lower = array_map(strtolower(...), Casing::words($text));
            foreach ([Casing::Snake, Casing::Kebab] as $casing) {
                $cased = $casing->of($text);
                self::assertSame($lower, Casing::words($cased), $text);
                self::assertSame($cased, $casing->of($cased));
            }
            self::assertSame(array_map(strtoupper(...), $lower), Casing::words(Casing::ScreamingSnake->of($text)));
        }
    }

    /** @param list<string> $pieces */
    private static function random(array $pieces = self::PIECES): string
    {
        $text = '';
        for ($length = mt_rand(0, 8); $length > 0; --$length) {
            $text .= $pieces[mt_rand(0, \count($pieces) - 1)];
        }

        return $text;
    }
}
