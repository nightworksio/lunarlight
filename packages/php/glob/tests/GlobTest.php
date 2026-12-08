<?php

declare(strict_types=1);

namespace Lunarlight\Glob\Tests;

use Lunarlight\Glob\Glob;
use Lunarlight\Glob\GlobError;
use Lunarlight\Glob\Options;
use Lunarlight\Glob\Reason;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/** What the vectors do not ask: the API around a glob, its messages, and the edges the crate's own tests hold. */
final class GlobTest extends TestCase
{
    private static function path(string $glob, string $path): bool
    {
        return Glob::new($glob)->matches($path);
    }

    private static function read(string $glob, string $path): bool
    {
        return Glob::with($glob, Options::new()->classes(true)->escapes(true))->matches($path);
    }

    private static function within(string $glob, string $path): bool
    {
        return Glob::with($glob, Options::new()->deep(false))->matches($path);
    }

    private static function classes(string $glob, string $path): bool
    {
        return Glob::with($glob, Options::new()->classes(true))->matches($path);
    }

    private static function escapes(string $glob, string $path): bool
    {
        return Glob::with($glob, Options::new()->escapes(true))->matches($path);
    }

    public function testAGlobMatchesPathsFromTheRoot(): void
    {
        self::assertTrue(self::path('**/vendor/**', 'vendor/a/b.php'));
        self::assertTrue(self::path('**/vendor/**', 'Modules/Tax/vendor/b.php'));
        self::assertFalse(self::path('**/vendor/**', 'Modules/Tax/vendors/b.php'));
        self::assertFalse(self::path('**/vendor/**', 'vendor'));
        self::assertTrue(self::path('**/.*/**', '.claude/x.php'));
        self::assertFalse(self::path('**/.*/**', 'a/b.c/x'));
        self::assertTrue(self::path('lang/??/*.php', 'lang/nl/auth.php'));
        self::assertFalse(self::path('lang/??/*.php', 'lang/nl/x/auth.php'));
        self::assertFalse(self::path('lang/?', 'lang/'));
        self::assertTrue(self::path('a/b', 'a/b'));
        self::assertFalse(self::path('a/b', 'a/c'));
        self::assertFalse(self::path('a/b', 'a/bc'));
        self::assertTrue(self::path('[ab]\{x}!', '[ab]\{x}!'));
        self::assertFalse(self::path('[ab]', 'a'));
    }

    public function testAStarAndAQuestionMarkStayWithinTheirSegment(): void
    {
        self::assertTrue(self::path('config/*.php', 'config/.php'));
        self::assertFalse(self::path('config/*.php', 'config/cache/app.php'));
        self::assertFalse(self::path('a?b', 'a/b'));
        self::assertTrue(self::path('?', 'é'));
        self::assertFalse(self::path('??', 'é'));
        self::assertTrue(self::path('*', ''));
        self::assertTrue(self::path('*', '.env'));
    }

    public function testADeepSegmentTakesAnyNumberOfSegments(): void
    {
        self::assertTrue(self::path('bootstrap/**', 'bootstrap/cache/packages.php'));
        self::assertTrue(self::path('bootstrap/**', 'bootstrap/'));
        self::assertFalse(self::path('bootstrap/**', 'bootstrap'));
        self::assertTrue(self::path('**/*.php', 'Kernel.php'));
        self::assertFalse(self::path('**/*.php', 'app/Http/Kernel.phpx'));
        foreach (['a/b', 'a/x/b', 'a/x/y/b'] as $path) {
            self::assertTrue(self::path('a/**/b', $path), $path);
        }
        self::assertFalse(self::path('a/**/b', 'a/xb'));
        self::assertFalse(self::path('a/**/b', 'ab'));
        self::assertTrue(self::path('**', ''));
        self::assertTrue(self::path('**', 'a/b/c'));
        self::assertTrue(self::path('**/**/x', 'x'));
        self::assertTrue(self::path('a/**/**/b', 'a/b'));
        self::assertFalse(self::path('a**', 'a/b/c'));
        self::assertTrue(self::path('a**', 'abc'));
        self::assertTrue(self::path('***', 'abc'));
        self::assertFalse(self::path('***', 'a/b'));
        self::assertFalse(self::path('**a', 'x/a'));
    }

    /** @return iterable<string, array{string, string, bool}> */
    public static function flat(): iterable
    {
        foreach ([
            ['org/*', 'org/x', true], ['org/*', 'org/', true], ['org/*', 'org/a/b', false], ['org/*', 'org', false],
            ['org/*', 'org/x/', false], ['refs/tags/v?.*', 'refs/tags/v1.2', true], [
                'refs/tags/v?.*',
                'refs/tags/v12.2',
                false,
            ],
            ['*', 'a/b', false], ['*/*', 'a/b', true], ['**', 'abc', true], ['**', 'a/b', false], [
                'org/**',
                'org/a/b',
                false,
            ],
            ['*.*.*', '2.11.7', true], [
                '*.*.*',
                'latest',
                false,
            ], ['*.*.*', '..', true], ['', '', true], ['', '1', false],
            ['*a*', 'aa', true], ['*a*', 'bbb', false], ['a*b*c', 'aXXbYc', true], ['a*b*c', 'aXXcYb', false],
        ] as [$glob, $path, $matched]) {
            yield "{$glob} {$path}" => [$glob, $path, $matched];
        }
    }

    #[DataProvider('flat')]
    public function testWithoutDeepSegmentsAPathHasAsManySegmentsAsTheGlob(
        string $glob,
        string $path,
        bool $matched,
    ): void {
        self::assertSame($matched, self::within($glob, $path));
    }

    public function testALongRunOfStarsIsAnsweredAtOnce(): void
    {
        $glob = str_repeat('*a', 1024);
        self::assertFalse(self::within($glob, str_repeat('a', 1023)));
        self::assertTrue(self::within($glob, str_repeat('a', 1024)));
        $deep = str_repeat('**/', 1365) . 'b';
        $path = str_repeat('a/', 2000);
        self::assertFalse(self::path($deep, $path));
        self::assertTrue(self::path($deep, "{$path}b"));
    }

    public function testAGlobLongerThanIsReadIsRefused(): void
    {
        $longest = str_repeat('a', Glob::MOST_BYTES);
        self::assertSame($longest, Glob::new($longest)->text());
        try {
            Glob::new("{$longest}a");
            self::fail('a glob past its most bytes is refused');
        } catch (GlobError $error) {
            self::assertSame(Reason::TooLong, $error->reason());
            self::assertSame('too_long', $error->kind());
            self::assertSame(Glob::MOST_BYTES + 1, $error->length);
            self::assertSame('the glob is 4097 bytes long, and at most 4096 are read', $error->getMessage());
        }
    }

    /** @return iterable<string, array{string, Options, string, ?int}> */
    public static function bases(): iterable
    {
        $both = Options::new()->classes(true)->escapes(true);
        foreach ([
            ['packages/*', Options::new(), 'packages', 2],
            ['src/Modules/*/Package?', Options::new(), 'src/Modules', 4],
            ['libs/money', Options::new(), 'libs/money', 2],
            ['*/packages', Options::new(), '', 2],
            ['modules/**/composer.json', Options::new(), 'modules', null],
            ['modules/**', Options::new(), 'modules', null],
            ['', Options::new(), '', 1],
            ['a/b/', Options::new(), 'a/b/', 3],
            ['org/**', Options::new()->deep(false), 'org', 2],
            ['a\*b/c/*', $both, 'a*b/c', 3],
            ['a/[bc]/d', $both, 'a', 3],
            ['a/[bc/d', $both, 'a/[bc/d', 3],
            ['a\/b', $both, 'a\/b', 2],
            ['[x]', $both, '', 1],
            ['x\/[c]/*', Options::new(), 'x\/[c]', 3],
        ] as [$glob, $options, $base, $depth]) {
            yield "'{$glob}'" => [$glob, $options, $base, $depth];
        }
    }

    #[DataProvider('bases')]
    public function testAGlobKnowsTheDirectoryItsPathsAreInAndHowDeepTheyGo(
        string $glob,
        Options $options,
        string $base,
        ?int $depth,
    ): void {
        $read = Glob::with($glob, $options);
        self::assertSame([$base, $depth], [$read->base(), $read->depth()]);
    }

    public function testAGlobWithoutWildcardsIsLiteral(): void
    {
        foreach ([
            'a/b' => true,
            '' => true,
            'a/*' => false,
            '?' => false,
            '**' => false,
            '[a]' => true,
            'a\*' => false,
        ] as $glob => $literal) {
            self::assertSame($literal, Glob::new($glob)->isLiteral(), $glob);
        }
        $both = Options::new()->classes(true)->escapes(true);
        foreach (['[a]' => false, 'a\*' => true, 'a\[b]' => true, '[ab' => true] as $glob => $literal) {
            self::assertSame($literal, Glob::with($glob, $both)->isLiteral(), $glob);
        }
        $escaped = Glob::with('a\*b\[x]', $both);
        self::assertTrue($escaped->matches('a*b[x]'));
        self::assertFalse($escaped->matches('a\*b\[x]'));
    }

    public function testClassesAreReadOnlyWhereAskedFor(): void
    {
        self::assertTrue(self::path('[ab]', '[ab]'));
        $glob = Glob::with('[ab]', Options::new()->classes(true));
        self::assertTrue($glob->matches('a'));
        self::assertTrue($glob->matches('b'));
        self::assertFalse($glob->matches('c'));
        self::assertFalse($glob->matches('[ab]'));
        self::assertFalse($glob->matches(''));
        self::assertFalse($glob->matches('ab'));
        self::assertEquals(Options::new(), Options::new()->classes(false)->escapes(false)->confined(false)->deep(true));
        self::assertEquals(
            new Options(false, true, true, true),
            Options::new()->deep(false)->confined(true)->classes(true)->escapes(true),
        );
    }

    /** @return iterable<string, array{string, string, string}> */
    public static function members(): iterable
    {
        foreach ([
            ['x[a-c]', 'xb', 'xd'], ['x[a-c]', 'xa', 'x-'], ['x[a-c]', 'xc', 'x`'], ['x[!a-c]', 'xd', 'xb'],
            ['x[^a-c]', 'xd', 'xa'], ['[]a]', ']', 'b'], ['[!]a]', 'b', ']'], ['[^]]', 'a', ']'], ['[a-]', '-', 'b'],
            ['[-a]', '-', 'b'], [
                '[.]env',
                '.env',
                'xenv',
            ], ['[é-ê]', 'ê', 'e'], ['[a-a]', 'a', 'b'], ['[*?]', '*', 'a'],
            ['[!!]', 'a', '!'], ['[a!]', '!', 'b'], ['[a^]', '^', 'b'], ['[!z-a]', 'q', '/'],
        ] as [$glob, $taken, $refused]) {
            yield "{$glob} {$taken} {$refused}" => [$glob, $taken, $refused];
        }
    }

    #[DataProvider('members')]
    public function testAClassTakesItsMembersAndRangesOrWithANegationEveryOther(
        string $glob,
        string $taken,
        string $refused,
    ): void {
        self::assertTrue(self::classes($glob, $taken));
        self::assertFalse(self::classes($glob, $refused));
    }

    public function testAClassNeverTakesASlashAndEndsWithinItsSegment(): void
    {
        foreach (['a', 'b', 'z', 'y'] as $path) {
            self::assertFalse(self::classes('[z-a]', $path), $path);
        }
        self::assertFalse(self::classes('a[!b]c', 'a/c'));
        self::assertFalse(self::classes('a[!x]', 'a/'));
        self::assertTrue(self::classes('a[/]b', 'a[/]b'));
        self::assertFalse(self::classes('a[/]b', 'a/b'));
        foreach (['[ab', '[a/b]', '[!]', '[]', '[a-'] as $glob) {
            self::assertTrue(self::classes($glob, $glob), $glob);
        }
        self::assertTrue(self::classes('**/[ab]/*', 'x/a/y'));
        self::assertTrue(self::classes('**/[ab]/*', 'b/y'));
    }

    public function testAnEscapeTakesTheNextCharacterAsItselfOnlyWhereAskedFor(): void
    {
        self::assertTrue(self::path('a\*', 'a\x'));
        self::assertFalse(self::path('a\*', 'a*'));
        foreach ([
            ['a\*', 'a*', 'ax'],
            ['a\?', 'a?', 'ab'],
            ['a\\', 'a\\', 'a'],
            ['\**', '*x', 'x'],
            ['\**/x', '*/x', 'a/b/x'],
        ] as [$glob, $taken, $refused]) {
            self::assertTrue(self::escapes($glob, $taken), $glob);
            self::assertFalse(self::escapes($glob, $refused), $glob);
        }
        foreach ([
            ['\a\b', 'ab'],
            ['a\\\\', 'a\\'],
            ['a\/b', 'a\/b'],
            ['a\ b', 'a b'],
            ['[ab]', '[ab]'],
        ] as [$glob, $path]) {
            self::assertTrue(self::escapes($glob, $path), $glob);
        }
    }

    public function testAnEscapeInsideAClassTakesTheNextCharacterAsAMember(): void
    {
        foreach ([
            ['[\]]', ']', '\\'], ['[\!a]', '!', 'b'], ['[\^a]', '^', 'b'], ['[a\-c]', '-', 'b'], ['[\a-\c]', 'b', 'd'],
            ['[\\\\]', '\\', 'a'], ['x[!\]]', 'xa', 'x]'],
        ] as [$glob, $taken, $refused]) {
            self::assertTrue(self::read($glob, $taken), $glob);
            self::assertFalse(self::read($glob, $refused), $glob);
        }
        foreach (['[a\\', '[a-\\', '[\\'] as $glob) {
            self::assertTrue(self::read($glob, $glob), $glob);
        }
        $classes = Glob::with('[\]]', Options::new()->classes(true));
        self::assertTrue($classes->matches('\]'));
        self::assertFalse($classes->matches(']'));
    }

    public function testAGlobIsShownAsItIsWritten(): void
    {
        $glob = Glob::new('src/**/*.rs');
        self::assertSame('src/**/*.rs', $glob->text());
        self::assertSame('src/**/*.rs', (string) $glob);
    }

    public function testTextThatIsNoUtf8IsReadWithEachBrokenPieceAsAReplacementCharacter(): void
    {
        $glob = Glob::new("a\xFF*");
        self::assertSame("a\u{FFFD}*", $glob->text());
        self::assertTrue($glob->matches("a\xFFb"));
        self::assertTrue($glob->matches("a\u{FFFD}"));
        self::assertTrue(Glob::new('?')->matches("\xC3"));
    }

    /** @return iterable<string, array{string, ?Reason}> */
    public static function below(): iterable
    {
        foreach ([
            ['a/b', null], ['', null], [
                './a//b/',
                null,
            ], ['..a/b..', null], ['...', null], ['ab:c', null], ['1:b', null],
            ['a:b', Reason::Absolute], ['/etc', Reason::Absolute], ['\server\share', Reason::Absolute],
            ['C:/x', Reason::Absolute], ['c:x', Reason::Absolute], ['a\b', Reason::Backslash], ['..', Reason::Parent],
            ['a/../b', Reason::Parent], ['a/..', Reason::Parent], ['../a\b', Reason::Backslash],
        ] as [$path, $reason]) {
            yield "'{$path}'" => [$path, $reason];
        }
    }

    #[DataProvider('below')]
    public function testAPathStaysBelowItsRootUnlessItStartsAtOneOrClimbs(string $path, ?Reason $reason): void
    {
        try {
            Glob::staysBelow($path);
            self::assertNull($reason);
        } catch (GlobError $error) {
            self::assertSame($reason, $error->reason);
            self::assertNull($error->length);
        }
    }

    public function testEachRefusalSaysWhatIsWrong(): void
    {
        foreach ([
            [Reason::Absolute, 'it starts at the root of a file system, not below it'],
            [Reason::Parent, 'a segment of it is `..`, which climbs out of its root'],
            [Reason::Backslash, 'it holds a `\`, which one file system reads as a separator and another does not'],
        ] as [$reason, $said]) {
            self::assertSame($said, new GlobError($reason)->getMessage());
        }
    }

    public function testAConfinedGlobIsRefusedWhereItLeavesAndMatchesNoPathThatDoes(): void
    {
        $confined = Options::new()->confined(true);
        foreach ([
            '../x/*' => Reason::Parent,
            '/x/*' => Reason::Absolute,
            'x\*' => Reason::Backslash,
        ] as $glob => $reason) {
            try {
                Glob::with($glob, $confined);
                self::fail("{$glob} leaves its root");
            } catch (GlobError $error) {
                self::assertSame($reason, $error->reason);
            }
        }
        self::assertTrue(self::path('../x/*', '../x/a'));
        $glob = Glob::with('*/x', $confined);
        self::assertTrue($glob->matches('a/x'));
        self::assertFalse($glob->matches('../x'));
        self::assertTrue(self::path('*/x', '../x'));
        $all = Glob::with('**', $confined);
        self::assertTrue($all->matches('a/b'));
        self::assertFalse($all->matches('/etc/passwd'));
        self::assertFalse($all->matches('a/../../b'));
    }
}
