<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners\Tests;

use Lunarlight\Bytes\Pcre;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Codeowners\Internal\Folding;
use Lunarlight\Codeowners\Internal\Go;
use Lunarlight\Codeowners\Internal\Program;
use Lunarlight\Codeowners\Internal\Refused;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * A Go regular expression as Forgejo writes it, read as the Rust `regex` crate reads the
 * expression the crate writes it as, and matched by this package's own automaton.
 */
final class GoTest extends TestCase
{
    /** @return iterable<string, array{string, string, bool}> */
    public static function taken(): iterable
    {
        $cases = [
            // Perl classes and word boundaries are ASCII, as Go reads them.
            ['\d+', '123', true], ['\d', '٣', false], ['\D', '٣', true], ['\w+', 'a_Z9', true], ['\w', 'é', false],
            ['\W', 'é', true], ['\s', "\u{c}", true], ['\s', "\u{b}", false], [
                '\s',
                "\u{a0}",
                false,
            ], ['\S', "\u{a0}", true],
            [
                '[\d\s]+',
                '1 2',
                true,
            ], ['[\D]', 'x', true], ['[\D]', '1', false], ['[^\W]', 'a', true], ['[^\W]', 'é', false],
            ['.*\bx\b.*', 'a x b', true], ['.*\bx\b.*', 'axb', false], ['.*é\bx.*', 'éx', true], ['a\Bb', 'ab', true],
            ['a\B', 'a', false], ['\b', '', false], ['\B', '', true], ['a\b', 'a', true],
            // A class reads brackets and set operators as characters, as Go does.
            ['[a[b]', '[', true], ['[a&&b]', '&', true], ['[--a]', '0', true], ['[~~]', '~', true], ['[]a]', ']', true],
            ['[^]a]', 'b', true], ['[^]a]', ']', false], ['[a-]', '-', true], ['[-a]', '-', true], ['[\]]', ']', true],
            ['[\x41-\x{43}]', 'B', true], ['[^a]', "\n", true], [
                '[[:alpha:]]+',
                'abc',
                true,
            ], ['[[:^digit:]]', 'a', true],
            ['[[:^digit:]]', '1', false], ['[[:x]', '[', true], ['[[:x]', ':', true], ['[[:word:]]', '_', true],
            ['[[:alpha:]]', 'é', false], ['[^[:alpha:]]', 'é', true],
            // Escapes are read as Go reads them.
            ['a\.b', 'a.b', true], ['a\.b', 'axb', false], ['\Qa.b*\E+', 'a.b**', true], ['\Qa.b', 'a.b$', true],
            ['\Qa.b', 'a.b', false], ['a\Q\E*', 'aaa', true], ['\101\0', "A\0", true], ['\12', "\n", true],
            ['\x41\x{1F600}', 'A😀', true], ['\a\f\t\n\r\v', "\u{7}\u{c}\t\n\r\u{b}", true], ['\_\ \<\>', '_ <>', true],
            ['\Aa\z', 'a', true],
            // Repetitions are read as Go reads them.
            ['a{2}', 'aa', true], ['a{2,}', 'aaaa', true], ['a{1,2}?b', 'ab', true], ['a*?b', 'aab', true],
            ['a{,2}', 'a{,2}', true], ['a{x}', 'a{x}', true], ['a{02}', 'a{02}', true], ['a{0}b', 'b', true],
            ['{', '{', true], ['a{2', 'a{2', true], ['a{2,', 'a{2,', true], ['a{1000}', str_repeat('a', 1000), true],
            ['^*a', 'a', true], ['a{2,3}', 'aaaa', false], ['a{2,3}', 'a', false], ['a{0,0}', '', true],
            // Flags set alone, or an empty quote, stand between an item and the repetition after them,
            // which repeats the item, and between two repetitions, where the second repeats the first
            // and is not nested in it.
            ['a(?i)*b', 'aaB', true], ['a(?i)*b', 'AaB', false], ['a(?i){2}', 'aa', true], ['a*(?i)*', 'aaa', true],
            ['a*\Q\E*', 'aaa', true], ['(a(?i))(?m)', 'a', true],
            // Groups and flags are read as Go reads them.
            ['(?i)readme\.md', 'README.md', true], ['(?i)k', "\u{212a}", true], ['(?i:a)b', 'Ab', true],
            ['(?i:a)b', 'AB', false], ['(?i)a(?-i)b', 'Ab', true], [
                '(?i)a(?-i)b',
                'AB',
                false,
            ], ['(?ii-i)a', 'a', true],
            ['(?ii-i)a', 'A', false], ['(?s).', "\n", true], ['.', "\n", false], ['(?U)a+', 'a', true],
            ["(?m)a$\n^b", "a\nb", true], ['(?)a', 'a', true], ['(?P<x>a)(?<y>b)', 'ab', true], ['(a)|b', 'a', true],
            ['(?:a|b)c', 'bc', true], ['(?i)[a-c]', 'B', true], ['(?i)[^a]', 'A', false], [
                '(?i)[^\W]',
                "\u{212a}",
                true,
            ],
            [
                '(?i)[[:^lower:]]',
                'a',
                false,
            ], ['(?i)[[:^lower:]]', 'A', false], ['(?i)[[:^lower:]]', '1', true], ['(?i)ſ', 'S', true],
            // Every character stands for itself, however Rust would read it.
            ['a#b c', 'a#b c', true], [']}', ']}', true], ['é', 'é', true], ['é', 'e', false], ['(?i)é', 'É', true],
        ];
        foreach ($cases as [$expression, $path, $taken]) {
            yield json_encode(
                [$expression, $path],
                JSON_THROW_ON_ERROR | JSON_UNESCAPED_UNICODE,
            ) => [$expression, $path, $taken];
        }
    }

    /** @return iterable<string, array{string, string}> */
    public static function refusals(): iterable
    {
        $cases = [
            // A class Go refuses is refused.
            ['[a', 'missing closing ]: `[a`'], ['[]', 'missing closing ]'], ['[a-', 'missing closing ]'],
            ['[z-a]', 'invalid character class range: `z-a`'], ['[[:foo:]]', 'invalid character class range'],
            ['[\pL]', 'Unicode classes are not read'], ['[\q]', 'invalid escape sequence'],
            ['[a--b]', 'invalid character class range'],
            // An escape Go refuses is refused.
            ['a\\', 'trailing backslash at end of expression'], ['\pL', 'Unicode classes are not read'],
            [
                '\P{Greek}',
                'Unicode classes are not read',
            ], ['\1', 'invalid escape sequence'], ['\8', 'invalid escape sequence'],
            ['\q', 'invalid escape sequence'], ['\é', 'invalid escape sequence'], ['\C', 'invalid escape sequence'],
            ['\Z', 'invalid escape sequence'], ['\x', 'invalid escape sequence'], ['\xZ0', 'invalid escape sequence'],
            ['\x{}', 'invalid escape sequence'], [
                '\x{110000}',
                'invalid escape sequence',
            ], ['\x{41', 'invalid escape sequence'],
            // A repetition Go refuses is refused.
            ['a**', 'invalid nested repetition operator: `*`'], ['a*+', 'invalid nested repetition'],
            [
                'a{2}{3}',
                'invalid nested repetition',
            ], ['a*?*', 'invalid nested repetition'], ['a{2}*', 'invalid nested repetition'],
            [
                '*',
                'missing argument to repetition operator: `*`',
            ], ['(*)', 'missing argument'], ['a|*', 'missing argument'],
            ['(?i)*', 'missing argument'], [
                'a{1001}',
                'invalid repeat count: `{1001}`',
            ], ['a{2,1}', 'invalid repeat count'],
            ['a{1,1001}', 'invalid repeat count'], ['a{99999999999}', 'invalid repeat count'],
            // A group or flags Go refuses are refused.
            ['(?x)a', 'invalid or unsupported Perl syntax: `(?x`'], ['(?u)a', 'invalid or unsupported Perl syntax'],
            ['(?R)a', 'invalid or unsupported Perl syntax'], ['(?-)a', 'invalid or unsupported Perl syntax'],
            ['(?i-)a', 'invalid or unsupported Perl syntax'], [
                '(?i-m-s)a',
                'invalid or unsupported Perl syntax: `(?i-m-`',
            ],
            ['(?', 'invalid or unsupported Perl syntax'], ['(?i', 'invalid or unsupported Perl syntax'],
            ['(?P<>a)', 'invalid named capture'], [
                '(?P<a-b>a)',
                'invalid named capture',
            ], ['(?<a', 'invalid named capture'],
            [
                '(?P=a)',
                'invalid or unsupported Perl syntax',
            ], ['a)', 'unexpected ): `)`'], ['(a', 'missing closing ): `(a`'],
            // What Go reads and Rust refuses is refused in Rust's words.
            [
                str_repeat('(', 300) . 'a' . str_repeat(')', 300),
                'exceed the maximum number of nested parentheses/brackets (250)',
            ],
            ['(?P<1a>x)', 'invalid capture group character'], ['(?P<a>x)(?P<a>y)', 'duplicate capture group name'],
            ['a(?i)(?m)*', 'repetition operator missing expression'],
        ];
        foreach ($cases as [$expression, $said]) {
            yield json_encode($expression, JSON_THROW_ON_ERROR | JSON_UNESCAPED_UNICODE) => [$expression, $said];
        }
    }

    #[DataProvider('taken')]
    public function testAnExpressionTakesAPathAsRustTakesIt(string $expression, string $path, bool $taken): void
    {
        self::assertSame($taken, self::takes($expression, $path));
    }

    #[DataProvider('refusals')]
    public function testAnExpressionGoOrRustRefusesIsRefusedInTheirWords(string $expression, string $said): void
    {
        try {
            Go::read($expression);
            self::fail("{$expression} is read");
        } catch (Refused $refused) {
            self::assertSame($said, substr($refused->getMessage(), 0, \strlen($said)));
        }
    }

    public function testNestingIsCountedAsRustCountsIt(): void
    {
        // How deep each is nested in the expression Rust is given, which writes a Perl class as a
        // bracketed one, nested where it is negated within a class, and `\b` as a group.
        foreach ([
            ['a', 0], ['ab', 1], ['a*', 1], ['a|b', 1], ['(?i)a', 1], ['\b', 1], ['\d', 1], ['\D', 1], ['\s', 2],
            ['\S', 2], ['[a]', 1], ['[^a]', 1], ['[a-z]', 1], ['[ab]', 2], ['[\d]', 1], ['[\s]', 2], ['[[:alpha:]]', 1],
            ['[a[:alpha:]]', 2], ['[a\D]', 3], ['[a\S]', 4],
        ] as [$inner, $depth]) {
            $groups = 250 - $depth;
            self::assertTrue(self::reads(str_repeat('(?:', $groups) . $inner . str_repeat(')', $groups)), $inner);
            ++$groups;
            self::assertFalse(self::reads(str_repeat('(', $groups) . $inner . str_repeat(')', $groups)), $inner);
        }
    }

    public function testAProgramIsBuiltNoLargerThanItsLimit(): void
    {
        $node = Go::read('a{100}');
        $program = Program::compile($node, 1 << 20);
        self::assertNotNull($program);
        self::assertSame(0, $program->bytes() % Program::BYTES);
        self::assertNull(Program::compile($node, $program->bytes() - 1));
        self::assertSame($program->bytes(), Program::compile($node, $program->bytes())?->bytes());
        self::assertNull(Program::compile($node, -1));
    }

    public function testAnExpressionIsTriedFromEveryPlaceUnlessItIsAnchoredAtTheStart(): void
    {
        self::assertTrue(self::anywhere('b', 'ab'));
        self::assertFalse(self::anywhere('^b', 'ab'));
        self::assertTrue(self::anywhere('^b|b', 'ab'));
        self::assertTrue(self::anywhere('(?m)^b', "a\nb"));
        self::assertTrue(self::anywhere('\bb', 'a b'));
        self::assertTrue(self::anywhere('^x|(?m)^b$', "a\nb"));
        self::assertFalse(self::anywhere('^x|(?m)^b$', "a\nbc"));
        self::assertTrue(self::anywhere('', 'a'));
        self::assertFalse(self::anywhere('x', ''));
        self::assertTrue(self::anywhere('a$', 'ba'));
        self::assertFalse(self::anywhere('a$', "a\n"));
        self::assertTrue(self::anywhere('(?m)a$', "a\n"));
        // A match of no characters, which starts past the first where alone its look holds.
        self::assertTrue(self::anywhere('\b', ' a'));
        self::assertFalse(self::anywhere('\b', '  '));
        self::assertTrue(self::anywhere('$', 'ab'));
    }

    public function testAnOrbitHoldsEveryCaseOfACharacter(): void
    {
        $orbit = Folding::orbit(0x4B);
        sort($orbit);
        self::assertSame([0x4B, 0x6B, 0x212A], $orbit);
        self::assertSame([0x31], Folding::orbit(0x31));
        self::assertContains(0x1E921, Folding::orbit(0x1E943));
    }

    /** Whether Go's `expression`, anchored as Forgejo anchors it, matches `path`. */
    private static function takes(string $expression, string $path): bool
    {
        return self::anywhere("^{$expression}$", $path);
    }

    /** Whether `expression` matches anywhere in `path`. */
    private static function anywhere(string $expression, string $path): bool
    {
        $program = Program::compile(Go::read($expression), 1 << 24);
        self::assertNotNull($program, $expression);

        return $program->matches(array_map(Utf8::ord(...), Pcre::pieces('//u', $path)));
    }

    private static function reads(string $expression): bool
    {
        try {
            Go::read($expression);
        } catch (Refused) {
            return false;
        }

        return true;
    }
}
