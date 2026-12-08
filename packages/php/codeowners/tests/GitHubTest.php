<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners\Tests;

use Lunarlight\Codeowners\Forge;
use Lunarlight\Codeowners\Internal\GitHub;
use Lunarlight\Codeowners\Reason;
use Lunarlight\Codeowners\Skip;
use Lunarlight\Glob\Glob;
use PHPUnit\Framework\TestCase;

/** A file as GitHub reads it: its patterns, its owners, and the lines it skips. */
final class GitHubTest extends TestCase
{
    /** GitHub's own example, from "About code owners" in GitHub's documentation. */
    private const string DOCUMENTED = <<<'TEXT'
        # This is a comment.
        # Each line is a file pattern followed by one or more owners.

        # These owners will be the default owners for everything in
        # the repo. Unless a later match takes precedence,
        # @global-owner1 and @global-owner2 will be requested for
        # review when someone opens a pull request.
        *       @global-owner1 @global-owner2

        # Order is important; the last matching pattern takes the most
        # precedence. When someone opens a pull request that only
        # modifies JS files, only @js-owner and not the global
        # owner(s) will be requested for a review.
        *.js    @js-owner #This is an inline comment.

        # You can also use email addresses if you prefer. They'll be
        # used to look up users just like we do for commit author
        # emails.
        *.go docs@example.com

        # Teams can be specified as code owners as well. Teams should
        # be identified in the format @org/team-name. Teams must have
        # explicit write access to the repository. In this example,
        # the octocats team in the octo-org organization owns all .txt files.
        *.txt @octo-org/octocats

        # In this example, @doctocat owns any files in the build/logs
        # directory at the root of the repository and any of its
        # subdirectories.
        /build/logs/ @doctocat

        # The `docs/*` pattern will match files like
        # `docs/getting-started.md` but not further nested files like
        # `docs/build-app/troubleshooting.md`.
        docs/*  docs@example.com

        # In this example, @octocat owns any file in an apps directory
        # anywhere in your repository.
        apps/ @octocat

        # In this example, @doctocat owns any file in the `/docs`
        # directory in the root of your repository and any of its
        # subdirectories.
        /docs/ @doctocat

        # In this example, any change inside the `/scripts` directory
        # will require approval from @doctocat or @octocat.
        /scripts/ @doctocat @octocat

        # In this example, @octocat owns any file in a `/logs` directory such as
        # `/build/logs`, `/scripts/logs`, and `/deeply/nested/logs`. Any changes
        # in a `/logs` directory will require approval from @octocat.
        **/logs @octocat

        # In this example, @octocat owns any file in the `/apps`
        # directory in the root of your repository except for the `/apps/github`
        # subdirectory, as its owners are left empty. Without an owner, changes
        # to `apps/github` can be made with the approval of any user who has
        # write access to the repository.
        /apps/ @octocat
        /apps/github

        # In this example, @octocat owns any file in the `/apps`
        # directory in the root of your repository except for the `/apps/github`
        # subdirectory, as this subdirectory has its own owner @doctocat
        /apps/ @octocat
        /apps/github @doctocat

        TEXT;

    public function testGitHubReadsItsDocumentedExamples(): void
    {
        foreach (['a', 'a/b/c.txt', '.hidden/x'] as $path) {
            self::assertTrue(self::takes('*', $path), $path);
        }
        self::assertTrue(self::takes('*.js', 'x.js'));
        self::assertTrue(self::takes('*.js', 'a/b/x.js'));
        self::assertFalse(self::takes('*.js', 'x.jsx'));
        self::assertTrue(self::takes('/build/logs/', 'build/logs/a'));
        self::assertTrue(self::takes('/build/logs/', 'build/logs/a/b'));
        self::assertFalse(self::takes('/build/logs/', 'a/build/logs/x'));
        self::assertFalse(self::takes('/build/logs/', 'build/logs'));
        self::assertTrue(self::takes('docs/*', 'docs/getting-started.md'));
        self::assertFalse(self::takes('docs/*', 'docs/build-app/troubleshooting.md'));
        self::assertFalse(self::takes('docs/*', 'a/docs/x'));
        self::assertTrue(self::takes('apps/', 'apps/x'));
        self::assertTrue(self::takes('apps/', 'a/b/apps/x/y'));
        self::assertFalse(self::takes('apps/', 'apps'));
        self::assertTrue(self::takes('/docs/', 'docs/a/b'));
        foreach (['build/logs/x', 'deeply/nested/logs/y', 'logs/z', 'logs'] as $path) {
            self::assertTrue(self::takes('**/logs', $path), $path);
        }
        self::assertTrue(self::takes('/apps/github', 'apps/github'));
        self::assertTrue(self::takes('/apps/github', 'apps/github/x'));
        self::assertFalse(self::takes('/apps/github', 'apps/githubber'));
        self::assertFalse(self::takes('/apps/github', 'x/apps/github'));
    }

    public function testGitHubReadsDoubleAsterisksFirstWithinAndLast(): void
    {
        self::assertTrue(self::takes('a/**/b', 'a/b'));
        self::assertTrue(self::takes('a/**/b', 'a/x/y/b'));
        self::assertFalse(self::takes('a/**/b', 'a/xb'));
        self::assertTrue(self::takes('a/**', 'a/x'));
        self::assertTrue(self::takes('a/**', 'a/x/y'));
        self::assertFalse(self::takes('a/**', 'a'));
        self::assertFalse(self::takes('a/**', 'b/a/x'));
        self::assertTrue(self::takes('**', 'a/b'));
        self::assertTrue(self::takes('/**/x', 'x'));
        self::assertTrue(self::takes('/**/x', 'a/x'));
        self::assertTrue(self::takes('a/**/', 'a/x'));
        self::assertFalse(self::takes('a/**/', 'a'));
    }

    public function testGitHubReadsOneCharacterAndCaseAsWritten(): void
    {
        self::assertTrue(self::takes('docs/?.md', 'docs/a.md'));
        self::assertTrue(self::takes('docs/?.md', 'docs/é.md'));
        self::assertFalse(self::takes('docs/?.md', 'docs/ab.md'));
        self::assertFalse(self::takes('docs/?.md', 'docs//.md'));
        self::assertFalse(self::takes('a.b', 'axb'));
        self::assertFalse(self::takes('Docs/', 'docs/x'));
        self::assertTrue(self::takes('a]b', 'a]b'));
    }

    public function testGitHubMatchesPathsAsGitignoreReadsItsPatterns(): void
    {
        foreach ([
            ['*', 'src/Money/Price.php', true],
            ['*.js', 'web/assets/app.js', true],
            ['*.js', 'web/assets/app.ts', false],
            ['Makefile', 'tools/Makefile', true],
            ['logs', 'build/logs/today.log', true],
            ['logs', 'build/logsheet.txt', false],
            ['apps/', 'src/apps/web/index.php', true],
            ['apps/', 'src/apps', false],
            ['/docs/', 'docs/build-app/troubleshooting.md', true],
            ['/docs/', 'src/docs/index.md', false],
            ['src/Money', 'src/Money/Price.php', true],
            ['src/Money', 'lib/src/Money/Price.php', false],
            ['src/Money.php', 'src/Money.php', true],
            ['docs/*', 'docs/getting-started.md', true],
            ['docs/*', 'docs/build-app/troubleshooting.md', false],
            ['/*', 'README.md', true],
            ['/*', 'src/Money.php', false],
            ['*.d', 'conf.d/app.ini', true],
            ['**/logs', 'deeply/nested/logs/today.log', true],
            ['**/logs', 'logs/today.log', true],
            ['src/**/Money.php', 'src/Money.php', true],
            ['src/**/Money.php', 'src/A/B/Money.php', true],
            ['src/**', 'src/A/Money.php', true],
            ['v?.php', 'v1.php', true],
            ['v?.php', 'v12.php', false],
            ['src?Money.php', 'src/Money.php', false],
            ['/Docs/', 'docs/index.md', false],
            ['*.md', 'README_md', false],
            ['/notes#', 'notes#', true],
            ['/notes#', 'notes', false],
        ] as [$pattern, $path, $taken]) {
            self::assertSame($taken, self::takes($pattern, $path), "{$pattern} {$path}");
        }
    }

    public function testGitHubRefusesWhatGitHubDoesNotRead(): void
    {
        foreach ([
            ['!x', Skip::Negated],
            ['\#x', Skip::EscapedComment],
            ['a[bc]', Skip::Bracket],
            ['[', Skip::Bracket],
            ['a\ b', Skip::Escape],
            ['a\*', Skip::Escape],
            ['/', Skip::NoPath],
            ['a//b', Skip::NoPath],
            ['//', Skip::NoPath],
            ['/a//', Skip::NoPath],
        ] as [$pattern, $skip]) {
            $globs = GitHub::globs($pattern);
            self::assertInstanceOf(Reason::class, $globs, $pattern);
            self::assertSame($skip, $globs->skip(), $pattern);
        }
        self::assertIsArray(GitHub::globs('a#b'));
        $longest = str_repeat('a', Glob::MOST_BYTES - \strlen('/**'));
        self::assertIsArray(GitHub::globs("/{$longest}"));
        $past = GitHub::globs("/{$longest}a");
        self::assertInstanceOf(Reason::class, $past);
        self::assertSame(Skip::PatternTooLong, $past->skip());
    }

    public function testGitHubReadsLoginsTeamsAndEmails(): void
    {
        foreach ([
            ['@u', 'user'],
            ['@o/t', 'team'],
            ['a@b.c', 'email'],
            ['@owner_username', 'user'],
        ] as [$word, $kind]) {
            $owner = GitHub::owner($word);
            self::assertSame([$kind, $word], [$owner?->kind(), $owner?->text()], $word);
        }
        foreach (['@o/t/x', '@', 'u', '@a@b', '@/t', '@o/', 'a@', 'a@b@c', 'a/b@c', '@a/'] as $word) {
            self::assertNull(GitHub::owner($word), $word);
        }
    }

    public function testGitHubOwnsEachPathOfItsOwnExampleByTheLastLineMatchingIt(): void
    {
        $read = Read::file(Forge::GitHub, self::DOCUMENTED);
        foreach ([
            ['README.md', ['@global-owner1', '@global-owner2']],
            ['web/app.js', ['@js-owner']],
            ['cmd/main.go', ['docs@example.com']],
            ['notes/todo.txt', ['@octo-org/octocats']],
            ['build/logs/today.log', ['@octocat']],
            ['docs/build-app/troubleshooting.md', ['@doctocat']],
            ['src/apps/web/index.php', ['@octocat']],
            ['scripts/deploy.sh', ['@doctocat', '@octocat']],
            ['deeply/nested/logs/today.log', ['@octocat']],
            ['apps/github/hook.rb', ['@doctocat']],
            ['apps/web/index.php', ['@octocat']],
        ] as [$path, $expected]) {
            self::assertSame($expected, Read::owners($read, [$path]), $path);
        }
        self::assertSame([], Read::skipped($read));
    }

    public function testGitHubReadsSpacesTabsAndACarriageReturnBetweenItsWords(): void
    {
        $read = Read::file(Forge::GitHub, "  src/\t @jo \t@acme/payments\r\n");
        self::assertSame(['@acme/payments', '@jo'], Read::owners($read, ['src/Money.php']));
    }

    public function testGitHubReadsACommentAfterAPatternAsNoOwner(): void
    {
        $read = Read::file(Forge::GitHub, "* @octocat\n/vendored/ # no owner\n*.js @js-owner #a comment @someone\n");
        self::assertSame([], Read::owners($read, ['vendored/lib.php']));
        self::assertSame(['@js-owner'], Read::owners($read, ['web/app.js']));
    }

    public function testGitHubSkipsEachLineItsSyntaxRefusesAndKeepsTheRest(): void
    {
        $read = Read::file(
            Forge::GitHub,
            "* @octocat\n!vendor/ @jo\n[Bb]uild/ @jo\n[build/ @jo\n\\#notes @jo\nsrc/ octocat\n/ @jo\nlib/ @jo\nsrc/ "
                . "\u{1b}[31mred\n",
        );
        self::assertSame(
            [
                [2, 'negated'],
                [3, 'class'],
                [4, 'class'],
                [5, 'escaped_comment'],
                [6, 'not_an_owner'],
                [7, 'no_path'],
                [9, 'not_an_owner'],
            ],
            Read::skipped($read),
        );
        self::assertSame(['@octocat'], Read::owners($read, ['vendor/lib.php']));
        self::assertSame(['@octocat'], Read::owners($read, ['src/Money.php']));
        self::assertSame(['@jo'], Read::owners($read, ['lib/Money.php']));
        $said = (string) $read->skipped()[6];
        self::assertStringContainsString('\u{1b}[31mred', $said);
        self::assertStringNotContainsString("\u{1b}", $said);
    }

    /** Whether a GitHub line of `pattern` takes `path`. */
    private static function takes(string $pattern, string $path): bool
    {
        $globs = GitHub::globs($pattern);
        self::assertIsArray($globs, $pattern);

        return array_any($globs, static fn(Glob $glob): bool => $glob->matches($path));
    }
}
