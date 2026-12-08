<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners\Tests;

use Lunarlight\Bytes\Pcre;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Codeowners\Codeowners;
use Lunarlight\Codeowners\CodeownersError;
use Lunarlight\Codeowners\Forge;
use Lunarlight\Codeowners\Internal\Fnmatch;
use Lunarlight\Codeowners\Internal\Forgejo;
use Lunarlight\Codeowners\Internal\GitHub;
use Lunarlight\Codeowners\Internal\Go;
use Lunarlight\Codeowners\Internal\Lines;
use Lunarlight\Codeowners\Internal\Program;
use Lunarlight\Codeowners\Internal\Quoted;
use Lunarlight\Codeowners\Internal\References;
use Lunarlight\Codeowners\Internal\Refused;
use Lunarlight\Codeowners\Kind;
use Lunarlight\Codeowners\Limits;
use Lunarlight\Codeowners\Section;
use PHPUnit\Framework\TestCase;

/** Each part of a file and an expression held at its edges, where one step more or less reads it another way. */
final class EdgesTest extends TestCase
{
    public function testEachRepetitionRepeatsItsItemAsOftenAsItSays(): void
    {
        foreach ([
            ['a?', '', true], ['a?', 'a', true], ['a?', 'aa', false], ['a+', '', false], ['a+', 'aa', true],
            ['a*', '', true], ['a*', 'aaa', true], [
                'a{2,3}',
                'aaa',
                true,
            ], ['a{2,}', 'a', false], ['a{2}', 'aaa', false],
            ['x1001}', 'x1001}', true], ['a{1,}?', 'aa', true],
        ] as [$expression, $path, $taken]) {
            self::assertSame($taken, self::takes($expression, $path), "{$expression} {$path}");
        }
    }

    public function testAnEscapeStandsForTheCharacterGoReadsIt(): void
    {
        foreach ([
            ['\1234', 'S4', true], ['\x{9}', "\t", true], [
                '\x{10FFFF}',
                "\u{10FFFF}",
                true,
            ], ['\x{D7FF}', "\u{D7FF}", true],
            ['\x{E000}', "\u{E000}", true], ['\Qa\b\E', 'a\b', true], ['\Qa\E*', 'aa', true],
            ['\x4a', 'J', true],
        ] as [$expression, $path, $taken]) {
            self::assertSame($taken, self::takes($expression, $path), $expression);
        }
        // What a quote holds is an item, even at the start, and a quote runs to the end, the `$`
        // after it a character.
        self::assertTrue(self::anywhere('\Qa\E*', 'aa'));
        self::assertTrue(self::anywhere('^\QaE', 'aE'));
        self::assertFalse(self::anywhere('^\QaE', 'E'));
    }

    public function testAClassTakesItsMembersAsGoReadsThem(): void
    {
        foreach ([
            ['[a:b:]]', 'b]', true], ['[a[:digit:]]', 'a', true], ['[[:digit:]a]', 'a', true], ['[ad]', 'a', true],
            ['[a-\x63]', 'b', true], ['[a-a]', 'a', true], ['[a-a]', 'b', false],
        ] as [$expression, $path, $taken]) {
            self::assertSame($taken, self::takes($expression, $path), $expression);
        }
    }

    public function testFlagsAreSetAndClearedAsTheySay(): void
    {
        self::assertTrue(self::takes('(?i)(?s)a.', "A\n"));
        self::assertFalse(self::takes('(?-s)a', 'A'));
        self::assertFalse(self::anywhere('(?-s)a$', "a\n"));
        self::assertTrue(self::takes('(?i).', 'A'));
        self::assertFalse(self::takes('(?i).', "\n"));
        self::assertTrue(self::takes('(?is).', "\n"));
        self::assertTrue(self::takes('.', "\t"));
        self::assertTrue(self::takes('.', "\u{b}"));
    }

    public function testWhatIsRefusedIsQuotedAsGoQuotesIt(): void
    {
        foreach ([
            ['(?<ab', 'invalid named capture: `(?<ab`'],
            ["(?<a\n>x)", "invalid named capture: `(?<a\n>`"],
            ['\xZ0', 'invalid escape sequence: `\xZ`'],
            ['\x{110000}', 'invalid escape sequence: `\x{`'],
            ['\x{D800}', 'invalid escape sequence: `\x{D800}`'],
            ['\x{DFFF}', 'invalid escape sequence: `\x{DFFF}`'],
            ['\C', 'invalid escape sequence: `\C`'],
            ['\1', 'invalid escape sequence: `\1`'],
            ['[\pL]', 'Unicode classes are not read: `\p`'],
            ['[b-a]', 'invalid character class range: `b-a`'],
            ['a{1,1001}', 'invalid repeat count: `{1,1001}`'],
            ['(?P<a>x)(?P<a>y)(?P<1>z)', 'duplicate capture group name'],
            ['(?P<1>x)(?P<a>y)(?P<a>z)', 'invalid capture group character'],
            ['(?P<1>x)a(?i)(?m)*', 'invalid capture group character'],
        ] as [$expression, $said]) {
            self::assertSame($said, self::refusal($expression), $expression);
        }
    }

    public function testEachPartNestsAsDeepAsRustCountsIt(): void
    {
        foreach ([
            ['^', 0], ['$', 0], ['\A', 0], ['\z', 0], ['\B', 1], ['()', 1], ['(?i:a)', 1], ['(?)a', 0], ['a(?)', 0],
            ['(?-i)a', 1], ['(?i-m)a', 1], ['(?i)(?m)', 1], ['[a\d]', 2],
        ] as [$inner, $depth]) {
            $groups = 250 - $depth;
            self::assertTrue(self::reads(str_repeat('(?:', $groups) . $inner . str_repeat(')', $groups)), $inner);
            ++$groups;
            self::assertFalse(self::reads(str_repeat('(?:', $groups) . $inner . str_repeat(')', $groups)), $inner);
        }
        // Flags set alone at the end are a part of their own.
        $deepest = str_repeat('(?:', 250) . 'a' . str_repeat(')', 250);
        self::assertTrue(self::reads($deepest));
        self::assertFalse(self::reads("{$deepest}(?i)"));
    }

    public function testAnAnchoredExpressionMatchesOnlyAtItsPlace(): void
    {
        self::assertFalse(self::anywhere('^$', 'a'));
        self::assertTrue(self::anywhere('^$', ''));
        self::assertTrue(self::anywhere('a$', 'ba'));
    }

    public function testAWordBoundaryKnowsEachEdgeOfTheAsciiWordCharacters(): void
    {
        foreach ([
            '_' => true,
            '^' => false,
            '`' => false,
            '0' => true,
            '9' => true,
            '/' => false,
            ':' => false,
            'A' => true,
            'Z' => true,
            '@' => false,
            '[' => false,
            'a' => true,
            'z' => true,
            '{' => false,
        ] as $character => $word) {
            self::assertSame($word, self::anywhere('^\b', (string) $character), (string) $character);
        }
    }

    public function testGitLabReadsOnPastALineTooLong(): void
    {
        $read = Read::file(Forge::GitLab, str_repeat('a', Limits::LINE_BYTES + 1) . "\n* @x\n");
        self::assertSame([[1, 'too_long']], Read::skipped($read));
        self::assertSame(['@x'], Read::owners($read, ['b']));
    }

    public function testGitLabFindsASectionByItsNameInAnyUnicodeCase(): void
    {
        $read = Read::file(Forge::GitLab, "[x]\na @a\n[Ä]\nb @b\n[ä]\nc @c\n");
        self::assertSame(
            ['codeowners', 'x', 'Ä'],
            array_map(static fn(Section $section): string => $section->name(), $read->sections()),
        );
        $read = Read::file(Forge::GitLab, "[x]\na @a\n[ä]\nb @b\n[Ä]\nc @c\n");
        self::assertSame(
            ['codeowners', 'x', 'ä'],
            array_map(static fn(Section $section): string => $section->name(), $read->sections()),
        );
    }

    public function testAHeadingNamesNoMoreDefaultOwnersThanAreRead(): void
    {
        $one = Limits::new()->owners(1);
        $read = Codeowners::with(Forge::GitLab, "[s] @a\nb\n", $one);
        self::assertSame([], Read::skipped($read));
        self::assertSame(['@a'], Read::owners($read, ['b']));
        // As an entry, its owners would be the one after its first space.
        $read = Codeowners::with(Forge::GitLab, "[s]@a @b\n", $one);
        self::assertSame([[1, 'too_many_owners']], Read::skipped($read));
        self::assertSame(2, $read->skipped()[0]->reason()->number());
        self::assertSame([], $read->rules());
    }

    public function testAnEscapedSlashStartsASegment(): void
    {
        self::assertSame('a/**/b', Fnmatch::glob('/a\/**/b'));
    }

    public function testForgejoStopsReadingAtALineOfSixtyFourKibibytesExactly(): void
    {
        $limits = Limits::new()->lineBytes(PHP_INT_MAX);
        $read = Codeowners::with(Forge::Forgejo, str_repeat('a', Forgejo::MOST_SCANNED) . "\nb @c\n", $limits);
        self::assertSame([[1, 'ends_reading']], Read::skipped($read));
        $read = Read::file(Forge::Forgejo, str_repeat('a', Forgejo::MOST_SCANNED - 1) . "\nb @c\n");
        self::assertSame([[1, 'too_long']], Read::skipped($read));
        self::assertSame(['@c'], Read::owners($read, ['b']));
    }

    public function testForgejoReadsExpressionsCompilingToTheirBoundTogether(): void
    {
        $program = Program::compile(Go::read('^\w{2}$'), Limits::COMPILED_LINE);
        self::assertNotNull($program);
        $total = 2 * $program->bytes();
        $text = "\\\\w{2} @a\n\\\\w{2} @b\n";
        self::assertSame(
            ['@a', '@b'],
            Read::owners(Codeowners::with(Forge::Forgejo, $text, Limits::new()->compiled($total)), ['ab']),
        );
        try {
            Codeowners::with(Forge::Forgejo, $text, Limits::new()->compiled($total - 1));
            self::fail('the expressions are read together');
        } catch (CodeownersError $error) {
            self::assertSame(Kind::Compiled, $error->reason);
        }
    }

    public function testForgejoNamesNoOwnerBeforeItReadsTheExpression(): void
    {
        self::assertSame([[1, 'no_owner']], Read::skipped(Read::file(Forge::Forgejo, "(\n")));
    }

    public function testForgejoListsTheOwnersItFinds(): void
    {
        $owners = Read::file(Forge::Forgejo, "a x@y @b\n")->rules()[0]->owners();
        self::assertSame([0], array_keys($owners));
        self::assertSame([['user', '@b']], Read::written($owners));
    }

    public function testALineEndingInACarriageReturnAndALineFeedIsReadWithoutThem(): void
    {
        $read = Codeowners::with(Forge::GitHub, "a @x\r\n", Limits::new()->lineBytes(4));
        self::assertSame([], Read::skipped($read));
        self::assertSame(['@x'], Read::owners($read, ['a']));
        self::assertSame([], Lines::of(''));
    }

    public function testABlankTextIsUnicodeWhiteSpaceAlone(): void
    {
        self::assertTrue(Lines::blank(''));
        self::assertTrue(Lines::blank(" \u{3000}\u{85}"));
        self::assertFalse(Lines::blank("\u{3000}x"));
    }

    public function testACarriageReturnIsQuotedAsItsEscape(): void
    {
        self::assertSame('a\rb', Quoted::escaped("a\rb"));
    }

    public function testGitLabFindsEachReferenceWhereItStarts(): void
    {
        self::assertSame(['a-', 'b'], References::names(Pcre::pieces('//u', '@a-@b')));
        self::assertSame([], References::roles(Pcre::pieces('//u', '@xdeveloper')));
        self::assertSame([], References::roles(Pcre::pieces('//u', 'a@developer')));
        self::assertSame(['developer', 'owner'], References::roles(Pcre::pieces('//u', '@@developer @@owner')));
        $local = str_repeat('a', 101);
        self::assertSame([substr($local, 1) . '@example'], References::emails(Pcre::pieces('//u', "{$local}@example")));
        self::assertSame(['a@b', 'c@d'], References::emails(Pcre::pieces('//u', 'a@b c@d')));
        self::assertSame(['y@z'], References::emails(Pcre::pieces('//u', 'x y@z w')));
    }

    public function testGitHubReadsAnEmailOfOneAtAndADomain(): void
    {
        self::assertSame('email', GitHub::owner('a@b')?->kind());
        self::assertNull(GitHub::owner('a'));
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

    private static function refusal(string $expression): string
    {
        try {
            Go::read($expression);
        } catch (Refused $refused) {
            return $refused->getMessage();
        }
        self::fail("{$expression} is read");
    }
}
