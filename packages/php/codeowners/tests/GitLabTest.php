<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners\Tests;

use Lunarlight\Bytes\Pcre;
use Lunarlight\Codeowners\Codeowners;
use Lunarlight\Codeowners\Forge;
use Lunarlight\Codeowners\Internal\Fnmatch;
use Lunarlight\Codeowners\Internal\GitLab;
use Lunarlight\Codeowners\Internal\References;
use Lunarlight\Codeowners\Limits;
use Lunarlight\Codeowners\Reason;
use Lunarlight\Codeowners\Section;
use Lunarlight\Codeowners\Skip;
use Lunarlight\Glob\Glob;
use Lunarlight\Glob\Options;
use PHPUnit\Framework\TestCase;

/** A file as GitLab reads it: its headings, its entries, its `fnmatch` patterns and the owners it finds. */
final class GitLabTest extends TestCase
{
    /** The examples of "Syntax of `CODEOWNERS` file" in GitLab's documentation. */
    private const string DOCUMENTED = <<<'TEXT'
        # Specify a default Code Owner for all files with a wildcard:
        * @default-owner

        # Specify multiple Code Owners to a specific file:
        README.md @doc-team @tech-lead

        # Specify a Code Owner to all files with a specific extension:
        *.rb @ruby-owner

        # Specify Code Owners with usernames or email addresses:
        LICENSE @legal janedoe@gitlab.com

        # Use group names to match groups and nested groups:
        README @group @group/with-nested/subgroup

        # Specify a Code Owner to a directory and all its contents:
        /docs/ @all-docs
        /docs/* @root-docs
        /docs/**/*.md @markdown-docs  # Match specific file types in any subdirectory
        /db/**/index.md @index-docs   # Match a specific file name in any subdirectory

        # Use a section to group related rules:
        [Documentation]
        ee/docs    @docs
        docs       @docs

        # Assign a role as a Code Owner:
        /config/ @@maintainer

        TEXT;

    public function testAHeadingNamesItsSectionItsApprovalsAndItsDefaultOwners(): void
    {
        self::assertSame(['Docs', false, 0, ''], self::heading('[Docs]'));
        self::assertSame([' Docs ', true, 2, '@a @g/x'], self::heading('^[ Docs ][2] @a @g/x'));
        self::assertNull(self::heading('docs/'));
        self::assertNull(self::heading('^docs'));
        self::assertNull(self::heading('^ [x]'));
    }

    public function testAHeadingTakesOnlyDigitsAndSpacesAsItsApprovals(): void
    {
        foreach ([
            ['^[Name][2] @a', 2, '@a'],
            ['[Name][12]@a', 12, '@a'],
            ['[Name][ 1] @a', 1, '@a'],
            ['[Name][1 2] @a', 1, '@a'],
            ['[Name][] @a', 0, '@a'],
            ['[Name][ ] @a', 0, '@a'],
            ['[Name][99999999999] @a', 0xFFFF_FFFF, '@a'],
            ['[Name][@owner] @a path', 0, ''],
            ['[Name][x] @a', 0, ''],
            ['[Name][2x] @a', 0, ''],
            ['[Name]] @a', 0, ''],
            ['[Name] @a # @b', 0, '@a'],
            ['[Name] @a, @b', 0, '@a'],
            ['[Name] @a.b-c_d/e', 0, '@a.b-c_d/e'],
            ["[Name]\t@a", 0, '@a'],
            ["[Name]\u{b}@a\u{b}", 0, '@a'],
        ] as [$line, $approvals, $owners]) {
            $read = self::heading($line);
            self::assertIsArray($read, $line);
            self::assertSame([$approvals, $owners], [$read[2], $read[3]], $line);
        }
        foreach (['[Name][@owner] path', '[Name][x]', '[Name]]', '[]', '[ ]'] as $line) {
            self::assertIsArray(self::heading($line), $line);
        }
        self::assertSame("a\u{7}b", self::heading("[a\u{7}b]")[0] ?? null);
        self::assertSame('b', self::heading('[a]b] @x')[3] ?? null);
        self::assertSame('', self::heading('[]')[0] ?? null);
    }

    public function testAHeadingThatNeverClosesIsSkipped(): void
    {
        foreach (['[Docs', '^[Docs'] as $line) {
            $read = GitLab::headed($line, Limits::new());
            self::assertInstanceOf(Reason::class, $read, $line);
            self::assertSame(Skip::UnclosedHeading, $read->skip(), $line);
        }
    }

    public function testAnEntryPartsAtItsFirstSpaceNoBackslashStandsBefore(): void
    {
        self::assertSame(['a', '@x'], GitLab::split('a @x'));
        self::assertSame(['a', '@x @y'], GitLab::split("a\t \t@x @y"));
        self::assertSame(['path\ with\ spaces/*.md', '@owner'], GitLab::split('path\ with\ spaces/*.md @owner'));
        self::assertSame(['a\ ', 'b'], GitLab::split('a\  b'));
        self::assertSame(['a\ ', ''], GitLab::split('a\ '));
        self::assertSame(['a', ''], GitLab::split('a'));
        self::assertSame(['a', '@x'], GitLab::split("a\u{b}@x"));
        self::assertSame(["a\u{a0}@x", ''], GitLab::split("a\u{a0}@x"));
    }

    public function testAPatternIsKeptAndMatchedAsGitLabWritesIt(): void
    {
        foreach ([
            ['*', '/**/*'],
            ['README.md', '/**/README.md'],
            ['/docs/', '/docs/**/*'],
            ['docs/', '/**/docs/**/*'],
            ['\#notes', '/**/#notes'],
            ['a\#b', '/**/a\#b'],
            ['path\ with\ spaces/', '/**/path with spaces/**/*'],
            ['a\  b', '/**/a b'],
            ['/*', '/*'],
            ['', '/**/**/*'],
        ] as [$pattern, $normal]) {
            self::assertSame($normal, GitLab::normalized($pattern), $pattern);
        }
    }

    public function testALineIsStrippedOfSpacesAndNulsAndABlankOneIsPassed(): void
    {
        $read = Read::file(Forge::GitLab, "\u{a0}\n  # comment\n\0* @a\0\n\0 \t a b \u{b}\r\0 @c\n");
        self::assertSame([], Read::skipped($read));
        self::assertSame(['@a'], Read::owners($read, ['x']));
        self::assertSame('a', $read->rules()[1]->pattern());
        self::assertSame(['@c'], Read::owners($read, ['a']));
        $kept = Read::file(Forge::GitLab, "\u{a0}a @x\n");
        self::assertSame("\u{a0}a", $kept->rules()[0]->pattern());
    }

    public function testAnEntryNamingNoOwnerTakesItsHeadingsAndAnyOtherTextIsItsOwners(): void
    {
        $read = Read::file(Forge::GitLab, "[Docs] @d\ndocs/\nnone/ plain\nboth/ plain @x\n[Docs]\nagain/\n");
        self::assertSame(['@d'], Read::owners($read, ['docs/a']));
        self::assertSame([], Read::owners($read, ['none/a']));
        self::assertSame(['@x'], Read::owners($read, ['both/a']));
        self::assertSame([], Read::owners($read, ['again/a']));
    }

    public function testASectionIsOptionalOnlyWhereEveryHeadingOfItsEntriesIs(): void
    {
        $read = Read::file(
            Forge::GitLab,
            "^[Go]\n*.go @g\n[Ruby]\n*.rb @r\n^[Ruby]\n*.rake @r\n^[Empty]\n^[Replaced]\nx @a\n[Replaced]\n",
        );
        self::assertSame(
            [['codeowners', false], ['Go', true], ['Ruby', false], ['Empty', false], ['Replaced', true]],
            array_map(
                static fn(Section $section): array => [$section->name(), $section->optional()],
                $read->sections(),
            ),
        );
        $replaced = Read::file(Forge::GitLab, "^[A]\nx @a\n[A]\nx @b\n");
        self::assertFalse($replaced->sections()[1]->optional());
        self::assertSame([[2, 'replaced']], Read::skipped($replaced));
    }

    public function testALaterEntryOfTheSamePatternReplacesAnExemptionAndAnExemptionAnEntry(): void
    {
        $read = Read::file(Forge::GitLab, "* @a\n!*.rb\n*.rb @b\n[S]\ndocs/ @c\n!docs/\n");
        self::assertSame([[2, 'replaced'], [5, 'replaced']], Read::skipped($read));
        self::assertSame(['@b'], Read::owners($read, ['x.rb']));
        self::assertSame(['@a'], Read::owners($read, ['x.py']));
        self::assertSame(['@a'], Read::owners($read, ['docs/x.py']));
    }

    public function testGitLabOwnsEachPathOfItsOwnExamplesAsItsDocumentationSays(): void
    {
        $read = Read::file(Forge::GitLab, self::DOCUMENTED);
        self::assertSame([], Read::skipped($read));
        foreach ([
            ['app.py', ['@default-owner']],
            ['README.md', ['@doc-team', '@tech-lead']],
            ['lib/x.rb', ['@ruby-owner']],
            ['LICENSE', ['@legal', 'janedoe@gitlab.com']],
            ['a/README', ['@group', '@group/with-nested/subgroup']],
            ['docs/api/x.txt', ['@all-docs']],
            ['docs/x.txt', ['@root-docs']],
            ['docs/api/x.md', ['@markdown-docs']],
            ['docs/x.md', ['@markdown-docs']],
            ['db/a/b/index.md', ['@index-docs']],
            ['ee/docs', ['@default-owner', '@docs']],
            ['config/app.yml', ['@@maintainer', '@default-owner']],
        ] as [$path, $expected]) {
            self::assertSame($expected, Read::owners($read, [$path]), $path);
        }
        self::assertSame([['name', '@markdown-docs']], Read::written($read->rules()[7]->owners()));
        self::assertSame(
            [['name', '@group'], ['group', '@group/with-nested/subgroup']],
            Read::written($read->rules()[4]->owners()),
        );
        self::assertSame(1, $read->rules()[10]->section());
    }

    public function testGitLabReadsItsDocumentedExclusionsInTheirOwnSection(): void
    {
        $read = Read::file(
            Forge::GitLab,
            "* @username\n!pom.xml\n[Ruby]\n*.rb @ruby-team\n!/config/**/*.rb\n/config/routes.rb "
                . "@ops\n[Config]\n/config/ @ops-team\n",
        );
        self::assertSame([], Read::owners($read, ['pom.xml']));
        self::assertSame(['@ruby-team', '@username'], Read::owners($read, ['app/a.rb']));
        self::assertSame(['@ops-team', '@username'], Read::owners($read, ['config/routes.rb']));
        self::assertSame(['@ops-team', '@username'], Read::owners($read, ['config/x/y.rb']));
    }

    public function testGitLabIgnoresAnUnparsableHeadingAsItsDocumentationSays(): void
    {
        $read = Read::file(Forge::GitLab, "* @group\n\n[Section name\ndocs/ @docs_group\n");
        self::assertSame([[3, 'unclosed_heading']], Read::skipped($read));
        self::assertCount(1, $read->sections());
        self::assertSame(['@docs_group'], Read::owners($read, ['docs/a']));
        $named = Read::file(Forge::GitLab, "[Docs]\ndocs/**/* @group\n\n[Section name\ndocs/ @docs_group\n");
        self::assertSame(['@docs_group'], Read::owners($named, ['docs/a']));
        self::assertSame([[2, 'replaced'], [4, 'unclosed_heading']], Read::skipped($named));
        self::assertCount(1, $named->rules());
        self::assertSame(1, $named->rules()[0]->section());
    }

    public function testGitLabReadsMalformedAndUnknownOwnersAsItsDocumentationSays(): void
    {
        $read = Read::file(Forge::GitLab, "/path/* @group user_without_at_symbol @user_with_at_symbol\n");
        self::assertSame(['@group', '@user_with_at_symbol'], Read::owners($read, ['path/x']));
    }

    public function testAPatternLongerThanAGlobHoldsIsSkipped(): void
    {
        $text = '/' . str_repeat('a', Glob::MOST_BYTES + 1) . " @a\n* @b\n";
        $read = Codeowners::with(Forge::GitLab, $text, Limits::new()->lineBytes(PHP_INT_MAX));
        self::assertSame([[1, 'pattern_too_long']], Read::skipped($read));
        self::assertSame(['@b'], Read::owners($read, ['x']));
    }

    public function testGitLabReadsItsDocumentedFnmatchExamples(): void
    {
        self::assertTrue(self::takes('a?c', 'abc'));
        self::assertFalse(self::takes('a?c', 'ac'));
        foreach (['a', 'a/b/.hidden'] as $path) {
            self::assertTrue(self::takes('/**/*', $path), $path);
        }
        self::assertTrue(self::takes('/**/README.md', 'README.md'));
        self::assertTrue(self::takes('/**/README.md', 'a/README.md'));
        self::assertTrue(self::takes('/docs/README.md', 'docs/README.md'));
        self::assertFalse(self::takes('/docs/README.md', 'x/docs/README.md'));
        self::assertTrue(self::takes('/docs/*.md', 'docs/a.md'));
        self::assertFalse(self::takes('/docs/*.md', 'docs/a/b.md'));
        self::assertTrue(self::takes('/docs/**/index.md', 'docs/index.md'));
        self::assertTrue(self::takes('/docs/**/index.md', 'docs/a/b/index.md'));
        self::assertTrue(self::takes('/docs/**/*', 'docs/a'));
        self::assertTrue(self::takes('/docs/**/*', 'docs/a/b'));
        self::assertFalse(self::takes('/docs/**/*', 'docs'));
        self::assertTrue(self::takes('/**/docs', 'docs'));
        self::assertTrue(self::takes('/**/docs', 'a/docs'));
        self::assertFalse(self::takes('/**/docs', 'docs/a'));
        self::assertTrue(self::takes('/docs/**', 'docs/a'));
        self::assertFalse(self::takes('/docs/**', 'docs/a/b'));
        self::assertTrue(self::takes('/**/**/*.rb', 'config/database.rb'));
        self::assertTrue(self::takes('/**/**/*.rb', 'app/controllers/users/stars_controller.rb'));
        self::assertTrue(self::takes('/**/*.md', '.x.md'));
        self::assertTrue(self::takes('/**/path with spaces/*.md', 'path with spaces/a.md'));
        self::assertFalse(self::takes('/Docs/**/*', 'docs/a'));
        self::assertTrue(self::takes('/docs/index.*', 'docs/index.html'));
        self::assertTrue(self::takes('/docs/*spec*', 'docs/qa_specs.rb'));
        self::assertTrue(self::takes('/docs/*/README.md', 'docs/api/README.md'));
        self::assertFalse(self::takes('/docs/*/README.md', 'docs/a/b/README.md'));
    }

    public function testGitLabReadsClassesAsRubyDoesNeverAcrossASlash(): void
    {
        foreach ([
            ['/[abc].md', 'a.md', true],
            ['/[abc].md', 'd.md', false],
            ['/[!abc].md', 'd.md', true],
            ['/[!abc].md', 'a.md', false],
            ['/[^abc].md', 'd.md', true],
            ['/x[!abc]y', 'x/y', false],
            ['/x[/]y', 'x/y', false],
            ['/x[.-0]y', 'x/y', false],
            ['/x[.-0]y', 'x.y', true],
            ['/[a-c]x', 'bx', true],
            ['/[a-c]x', 'dx', false],
            ['/[\]]x', ']x', true],
            ['/[a-]', '-', true],
            ['/[a-]', 'a', true],
            ['/[a-]', 'b', false],
            ['/[é]', 'é', true],
            ['/[\a-\c]', 'b', true],
            ['/[a-\]]', ']', true],
            ['/[a-\]]', 'a', true],
            ['/[a-\]]', 'b', false],
        ] as [$pattern, $path, $taken]) {
            self::assertSame($taken, self::takes($pattern, $path), "{$pattern} {$path}");
        }
    }

    public function testAClassClosesAtItsFirstBracketAsRubyReadsIt(): void
    {
        self::assertNull(Fnmatch::glob('/[]x]'));
        self::assertFalse(self::takes('/[]]x', ']x'));
        self::assertSame('?x', Fnmatch::glob('/[!]x'));
        self::assertTrue(self::takes('/[!]x', 'ax'));
        self::assertFalse(self::takes('/[!]x', '/x'));
        self::assertTrue(self::takes('/[^]', 'a'));
        self::assertNull(Fnmatch::glob('/[/]'));
        self::assertSame('?', Fnmatch::glob('/[!/]'));
    }

    public function testAClassThatNeverClosesMatchesNothing(): void
    {
        foreach (['/[ab', '/[\\', '/[a-\\', '/[', '/x[a-', '/x[a\]'] as $pattern) {
            self::assertNull(Fnmatch::glob($pattern), $pattern);
        }
    }

    public function testAReversedRangeTakesItsTwoEnds(): void
    {
        foreach ([['z', true], ['a', true], ['m', false], ['-', false]] as [$path, $taken]) {
            self::assertSame($taken, self::takes('/[z-a]', $path), $path);
        }
    }

    public function testAClassRunsPastASlashItNeverTakes(): void
    {
        self::assertTrue(self::takes('/x[a/b]y', 'xay'));
        self::assertTrue(self::takes('/x[a/b]y', 'xby'));
        self::assertFalse(self::takes('/x[a/b]y', 'x/y'));
        self::assertSame('x[\a\b]y', Fnmatch::glob('/x[a/b]y'));
    }

    public function testAnEscapeTakesTheNextCharacterAndBeforeASlashIsASlash(): void
    {
        self::assertTrue(self::takes('/a\*b', 'a*b'));
        self::assertFalse(self::takes('/a\*b', 'axb'));
        self::assertTrue(self::takes('/a\?', 'a?'));
        self::assertTrue(self::takes('/a\[b]', 'a[b]'));
        self::assertTrue(self::takes('/a\\\b', 'a\b'));
        self::assertTrue(self::takes('/a\/b', 'a/b'));
        self::assertTrue(self::takes('/a\/**/b', 'a/x/b'));
        self::assertTrue(self::takes('/a\\', 'a'));
        self::assertFalse(self::takes('/a\\', 'a\\'));
        self::assertTrue(self::takes('/\**/x', '*/x'));
        self::assertFalse(self::takes('/\**/x', 'a/b/x'));
        self::assertSame('a]b{c}', Fnmatch::glob('/a]b{c}'));
    }

    public function testStarsAreOneStarUnlessTheyStartASegmentBeforeASlash(): void
    {
        self::assertSame('a/*', Fnmatch::glob('/a/**'));
        self::assertSame('a/*/b', Fnmatch::glob('/a/***/b'));
        self::assertSame('**/b', Fnmatch::glob('/**/**/**/b'));
        self::assertSame('a*/b', Fnmatch::glob('/a**/b'));
        self::assertTrue(self::takes('/a/***/b', 'a/x/b'));
        self::assertFalse(self::takes('/a/***/b', 'a/x/y/b'));
        self::assertTrue(self::takes('/**/b', 'b'));
    }

    public function testNamesRolesThenEmailsEachOnce(): void
    {
        self::assertSame(
            [
                ['name', '@b'],
                ['group', '@a/b'],
                ['name', '@a'],
                ['role', '@@developer'],
                ['email', 'a@x.y'],
                ['email', 'me@x.y'],
            ],
            Read::written(References::owners('@b a@x.y @@developer @a/b @b me@x.y @a')),
        );
        self::assertSame([], References::owners(''));
        self::assertSame([], References::owners('plain # words'));
    }

    public function testANameIsTheLongestPathGitLabReadsAfterAnAt(): void
    {
        foreach ([
            ['@user', ['user']],
            ['@user.', ['user']],
            ['@user-', ['user-']],
            ['@.user', ['.user']],
            ['@-user', []],
            ['@a', ['a']],
            ['@.', []],
            ['@_', ['_']],
            ['@a.git', ['a.gi']],
            ['@a.atom', ['a.ato']],
            ['@g/s/t', ['g/s/t']],
            ['@g/', ['g']],
            ['@g/-', ['g']],
            ['@g./s', ['g']],
            ['@a.git/b', ['a.gi']],
            ['x@user', []],
            ['@@user', []],
            ['_@user', []],
            ['(@user)', ['user']],
            ['a,@b,@c', ['b', 'c']],
            ['@a@b', ['a']],
            ['@é', []],
            ['@aé', ['a']],
        ] as [$text, $expected]) {
            self::assertSame($expected, References::names(self::characters($text)), $text);
        }
        $parts = implode('/', array_fill(0, 22, 'p'));
        self::assertSame([implode('/', array_fill(0, 21, 'p'))], References::names(self::characters("@{$parts}")));
        $long = str_repeat('a', 300);
        self::assertSame([str_repeat('a', 256)], References::names(self::characters("@{$long}")));
        self::assertSame([str_repeat('a', 256)], References::names(self::characters("@{$long}/b")));
    }

    public function testARoleIsDeveloperMaintainerOrOwnerInAnyCaseAndEndsAtASpace(): void
    {
        foreach ([
            ['@@developer', ['developer']],
            ['@@Maintainers', ['Maintainers']],
            ['@@OWNER @@owners', ['OWNER', 'owners']],
            ['@@developerss', []],
            ['@@developerx', []],
            ['@@reporter', []],
            ['x@@owner', []],
            ['@@@owner', []],
            ["@@owner\t@@developer", ['owner', 'developer']],
            ['@@owne', []],
        ] as [$text, $expected]) {
            self::assertSame($expected, References::roles(self::characters($text)), $text);
        }
    }

    public function testAnEmailIsFoundAnywhereAsGitLabFindsOne(): void
    {
        foreach ([
            ['a@b.c', ['a@b.c']],
            ['a@b.c.', ['a@b.c']],
            ['<a@b.c>', ['<a@b.c']],
            ['x,@y', ['x,@y']],
            ['a@b@c', ['a@b']],
            ['@a', []],
            ['a@', []],
            ['a@.', []],
            ['a@b c@d', ['a@b', 'c@d']],
        ] as [$text, $expected]) {
            self::assertSame($expected, References::emails(self::characters($text)), $text);
        }
        $local = str_repeat('x', 150);
        self::assertSame([str_repeat('x', 100) . '@d'], References::emails(self::characters("{$local}@d")));
        $domain = str_repeat('d', 300);
        self::assertSame(['a@' . str_repeat('d', 255)], References::emails(self::characters("a@{$domain}")));
    }

    /**
     * The heading `line` writes, with the default limits.
     *
     * @return array{string, bool, int, string}|null
     */
    private static function heading(string $line): ?array
    {
        $read = GitLab::headed($line, Limits::new());
        self::assertNotInstanceOf(Reason::class, $read, $line);

        return $read;
    }

    /** Whether GitLab's normalised `pattern` matches `path`. */
    private static function takes(string $pattern, string $path): bool
    {
        $written = Fnmatch::glob($pattern);

        return $written !== null && Glob::with($written, Options::new()->classes(true)->escapes(true))->matches($path);
    }

    /** @return list<string> */
    private static function characters(string $text): array
    {
        return Pcre::pieces('//u', $text);
    }
}
