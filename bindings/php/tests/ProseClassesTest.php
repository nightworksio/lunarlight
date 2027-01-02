<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Prose\Prose;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\TestCase;

/**
 * `Prose` of `Lunarlight\Prose\`, for what the vectors do not ask: the thresholds a caller sets
 * and leaves out, text that is not UTF-8, how much of a text is read, and the constants, which are
 * the crate's tables.
 */
final class ProseClassesTest extends TestCase
{
    /** A text of each kind, by the kind's name, in the crate's order. */
    private const array KINDS = [
        'prose' => 'Save changes',
        'url' => 'https://example.com/a',
        'email' => 'someone@example.com',
        'path' => 'src/logo.png',
        'identifier' => 'user_id',
        'css_classes' => 'btn-a btn-b',
        'number' => '100%',
        'color' => '#ff8800',
        'pattern' => 'yyyy-MM-dd',
        'mime' => 'image/logo.png',
        'regex' => '^.*$',
        'symbol' => '.*',
        'blank' => " \t",
        'other' => 'x',
    ];

    /** An identifier of each style, by the style's name, in the crate's order. */
    private const array STYLES = [
        'snake' => 'user_id',
        'screaming' => 'USER_ID',
        'kebab' => 'user-id',
        'camel' => 'userId',
        'pascal' => 'UserId',
        'dotted' => 'auth.failed',
    ];

    /** A pattern of each kind, by what it writes, in the crate's order. */
    private const array PATTERNS = ['date' => '%Y-%m-%d', 'printf' => '%1$s'];

    public function testEachKindIsAnsweredByItsName(): void
    {
        self::assertSame(Tables::of('prose')['KINDS'] ?? null, array_keys(self::KINDS));
        foreach (self::KINDS as $kind => $text) {
            self::assertSame($kind, Prose::kind($text), $text);
        }
    }

    public function testAnIdentifierHasAStyleAndNothingElseHasOne(): void
    {
        self::assertSame(Tables::of('prose')['STYLES'] ?? null, array_keys(self::STYLES));
        foreach (self::STYLES as $style => $text) {
            self::assertSame('identifier', Prose::kind($text), $text);
            self::assertSame($style, Prose::style($text), $text);
            self::assertNull(Prose::pattern($text), $text);
        }
        foreach (['Save', 'btn-a btn-b', '%d', '', "\xFF"] as $text) {
            self::assertNull(Prose::style($text), bin2hex($text));
        }
    }

    public function testAPatternSaysWhatItWritesAndNothingElseDoes(): void
    {
        self::assertSame(Tables::of('prose')['PATTERNS'] ?? null, array_keys(self::PATTERNS));
        foreach (self::PATTERNS as $pattern => $text) {
            self::assertSame('pattern', Prose::kind($text), $text);
            self::assertSame($pattern, Prose::pattern($text), $text);
            self::assertNull(Prose::style($text), $text);
        }
        foreach (['Save', 'user_id', 'Hello %s', '', "\xFF"] as $text) {
            self::assertNull(Prose::pattern($text), bin2hex($text));
        }
    }

    public function testAThresholdLeftOutIsTheConstant(): void
    {
        self::assertSame('prose', Prose::kind('ok'));
        self::assertSame('prose', Prose::kind('ok', null, null, null));
        self::assertSame(
            'prose',
            Prose::kind('ok', Prose::LEAST_LETTERS, Prose::LEAST_WORDS, Prose::LEAST_LETTER_SHARE),
        );
        self::assertSame('other', Prose::kind('ok', 3));
        self::assertSame('prose', Prose::kind('yes', 3));
        self::assertSame('prose', Prose::kind('x', 1));
        self::assertSame('other', Prose::kind('Save', null, 2));
        self::assertSame('prose', Prose::kind('Save it', null, 2));
        self::assertSame('other', Prose::kind('ab12', null, null, 0.75));
        self::assertSame('prose', Prose::kind('abc1', null, null, 0.75));
        self::assertSame('prose', Prose::kind('ab123456', null, null, 0.0));
        self::assertSame('other', Prose::kind('Hello!', null, null, 1));
        self::assertSame('other', Prose::kind('Save', null, null, NAN));
    }

    public function testACountBelowZeroAsksForNoneAndOnePastTheMostForTheMost(): void
    {
        self::assertSame('prose', Prose::kind('1/2', -1, -1, 0.0));
        self::assertSame('prose', Prose::kind('1/2', PHP_INT_MIN, PHP_INT_MIN, 0.0));
        self::assertSame('prose', Prose::kind('1/2', 0, 0, 0.0));
        self::assertSame('other', Prose::kind('1/2', 1, 0, 0.0));
        self::assertSame('other', Prose::kind('1/2', 0, 1, 0.0));
        self::assertSame('other', Prose::kind('Save', PHP_INT_MAX));
        self::assertSame('other', Prose::kind('Save', null, PHP_INT_MAX));
        self::assertSame('other', Prose::kind('Save', 4_294_967_296));
        // The thresholds are asked last, so they make prose of no token.
        self::assertSame('number', Prose::kind('12', 0, 0, 0.0));
        self::assertSame('blank', Prose::kind('', 0, 0, 0.0));
    }

    public function testTextThatIsNotUtf8IsReadAsWellAsItCanBe(): void
    {
        self::assertSame('symbol', Prose::kind("\xFF"));
        self::assertSame('prose', Prose::kind("Save\xFF"));
        self::assertSame('other', Prose::kind("\xFF\xFE12"));
        self::assertSame('other', Prose::kind("\xE2\x82x"));
    }

    public function testOnlyTheFirstBytesAreRead(): void
    {
        $ones = str_repeat('1', Prose::MOST_READ);
        self::assertSame('number', Prose::kind("{$ones}abcde"));
        self::assertSame('number', Prose::kind(substr($ones, 4) . 'abcde'));
        self::assertSame('other', Prose::kind(substr($ones, 5) . 'abcde'));
        // A character the bound falls inside of is not read, and is not read as U+FFFD either.
        self::assertSame('number', Prose::kind(substr($ones, 3) . "\u{1F389}x"));
        self::assertSame('number', Prose::kind(substr($ones, 1) . "\u{1F389}x"));
        self::assertSame('other', Prose::kind(substr($ones, 4) . "\u{1F389}x"));
        self::assertSame('number', Prose::kind(substr($ones, 2) . "\u{20AC}"));
        self::assertSame('other', Prose::kind(substr($ones, 3) . "\u{20AC}"));
        // A byte that is not UTF-8 is three as U+FFFD, and the bound is counted in those.
        self::assertSame('symbol', Prose::kind(str_repeat("\xFF", 5461) . '!Save'));
        self::assertSame('other', Prose::kind(str_repeat("\xFF", 5460) . '!Save'));
        self::assertSame('symbol', Prose::kind(str_repeat("\xFF", 20_000) . 'Save'));
    }

    public function testALongTextCostsNoMoreThanAShortOne(): void
    {
        self::assertSame('prose', Prose::kind(str_repeat('a', 4_000_000)));
        self::assertSame('other', Prose::kind('Save' . str_repeat("\xFF", 4_000_000)));
        self::assertSame('snake', Prose::style(str_repeat('a_', 2_000_000)));
        self::assertSame('printf', Prose::pattern(str_repeat('%s', 2_000_000)));
    }

    public function testTheConstantsAreTheRustCrates(): void
    {
        $tables = Tables::of('prose');
        self::assertSame($tables['MOST_READ'] ?? null, Prose::MOST_READ);
        self::assertSame($tables['THRESHOLDS'] ?? null, [
            'least_letter_share' => Prose::LEAST_LETTER_SHARE,
            'least_letters' => Prose::LEAST_LETTERS,
            'least_words' => Prose::LEAST_WORDS,
        ]);
    }
}
