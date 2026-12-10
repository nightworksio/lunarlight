<?php

declare(strict_types=1);

namespace Lunarlight\Secret\Tests;

use Lunarlight\Secret\Internal\Jwts;
use Lunarlight\Tools\Tables;
use Lunarlight\Tools\Vector;
use PHPUnit\Framework\TestCase;

/**
 * The withholder's JWTs are the Rust crate's rule's: the same tokens, read by the crate's own
 * pattern, in every text of the vectors of the withholder and of the redactor, which takes the
 * rule as its shape, and in every near miss of a token made of the crate's pieces.
 */
final class JwtsTest extends TestCase
{
    private const string MARKER = '[T]';

    public function testTheWithholderFindsWhatTheCratesPatternFinds(): void
    {
        $rule = Tables::of('secret')['JWT'];
        self::assertIsString($rule);
        $corpus = [...self::inputs('secret'), ...self::inputs('redact')];
        $vectors = \count($corpus);
        array_push($corpus, ...self::nearMisses());
        $tokens = 0;
        foreach ($corpus as $text) {
            self::assertSame(self::marked($rule, $text, $tokens), Jwts::withheld($text, self::MARKER), $text);
        }
        self::assertGreaterThan(1_000, $vectors);
        self::assertGreaterThan(50, $tokens);
    }

    /** `text` with each token the crate's `rule` finds as the marker, counted into `tokens`. */
    private static function marked(string $rule, string $text, int &$tokens): string
    {
        preg_match_all("/{$rule}/", $text, $found, PREG_OFFSET_CAPTURE | PREG_SET_ORDER);
        $marked = '';
        $at = 0;
        foreach ($found as $match) {
            [$token, $start] = $match[1];
            $marked .= substr($text, $at, $start - $at) . self::MARKER;
            $at = $start + \strlen($token);
            $tokens++;
        }

        return $marked . substr($text, $at);
    }

    /**
     * Every string of the input of every vector of `component`, without its seams.
     *
     * @return list<string>
     */
    private static function inputs(string $component): array
    {
        $texts = [];
        foreach (Vector::paths($component) as [$path]) {
            $text = file_get_contents($path);
            self::assertIsString($text);
            $vector = json_decode(str_replace('<>', '', $text), true, flags: JSON_THROW_ON_ERROR);
            self::assertIsArray($vector);
            $input = $vector['input'];
            self::assertIsArray($input);
            array_walk_recursive($input, static function (mixed $value) use (&$texts): void {
                if (\is_string($value)) {
                    $texts[] = $value;
                }
            });
        }

        return $texts;
    }

    /**
     * Every text of up to four of the crate's pieces of a token.
     *
     * @return list<string>
     */
    private static function nearMisses(): array
    {
        $pieces = Tables::of('secret')['JWT_PIECES'];
        self::assertIsArray($pieces);
        $texts = [''];
        $last = [''];
        for ($length = 0; $length < 4; $length++) {
            $next = [];
            foreach ($last as $text) {
                foreach ($pieces as $piece) {
                    self::assertIsString($piece);
                    $next[] = $text . $piece;
                }
            }
            array_push($texts, ...$next);
            $last = $next;
        }

        return $texts;
    }
}
