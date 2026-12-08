<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners\Tests;

use Lunarlight\Codeowners\Codeowners;
use Lunarlight\Codeowners\CodeownersError;
use Lunarlight\Codeowners\Forge;
use Lunarlight\Codeowners\Kind;
use Lunarlight\Codeowners\Limits;
use Lunarlight\Codeowners\Owner;
use Lunarlight\Codeowners\OwnerKind;
use Lunarlight\Codeowners\Reason;
use Lunarlight\Codeowners\Section;
use Lunarlight\Codeowners\Skip;
use Lunarlight\Codeowners\Skipped;
use Lunarlight\Problem\Code;
use PHPUnit\Framework\TestCase;

/**
 * What the vectors do not ask of a file read on each forge: the API around it, its limits, its
 * messages, and the crate's own cases.
 */
final class CodeownersTest extends TestCase
{
    private const string GITHUB = <<<'TEXT'
        # The default owners.
        *       @global-owner1 @global-owner2
        *.js    @js-owner #This is an inline comment.
        *.go docs@example.com
        *.txt @octo-org/octocats
        /apps/ @octocat
        /apps/github
        !/secret/ @nobody

        TEXT;

    private const string GITLAB = <<<'TEXT'
        # Required for all files
        * @general-approvers

        [Documentation] @docs-team
        docs/
        README.md
        *.txt

        ^[Database][2] @database-team
        model/db/
        model/db/database-setup.md @docs-team

        TEXT;

    public function testOnGitHubTheLastMatchingLineWins(): void
    {
        $read = Read::file(Forge::GitHub, self::GITHUB);
        self::assertSame(['@js-owner'], Read::owners($read, ['src/a.js']));
        self::assertSame(['@global-owner1', '@global-owner2'], Read::owners($read, ['README']));
        self::assertSame(['docs@example.com'], Read::owners($read, ['main.go']));
        self::assertSame(['@octocat'], Read::owners($read, ['apps/x.txt']));
        self::assertSame([], Read::owners($read, ['apps/github/x.js']));
        self::assertSame(['@js-owner', '@octo-org/octocats'], Read::owners($read, ['a.js', 'b.txt']));
        $team = $read->owners('a.txt');
        self::assertSame([['team', '@octo-org/octocats']], Read::written($team->owners()));
        self::assertSame(OwnerKind::Team, $team->owners()[0]->is());
        self::assertSame([5], Read::lines($team->rules()));
        self::assertSame([], Read::sections($read, ['a.js']));
        self::assertSame([[8, 'negated']], Read::skipped($read));
        self::assertSame(Forge::GitHub, $read->forge());
        self::assertSame([], $read->sections());
    }

    public function testOnGitHubALineNamingNoOwnerWinsWithNone(): void
    {
        $read = Read::file(Forge::GitHub, "/apps/ @octocat\n/apps/github\n");
        $ownership = $read->owners('apps/github/hook.rb');
        self::assertSame([2], Read::lines($ownership->rules()));
        self::assertSame([], $ownership->owners());
        self::assertSame([], $read->owners('src/Money.php')->rules());
    }

    public function testASkippedLineMatchesNothingAndAnEarlierLineWins(): void
    {
        $read = Read::file(Forge::GitHub, "* @a\nx[y] @b\n/x @c plain\n\\#x @d\nx\\y @e\n");
        foreach (['x[y]', 'x', '#x', 'x\y', 'xy'] as $path) {
            self::assertSame(['@a'], Read::owners($read, [$path]), $path);
        }
        self::assertSame(
            [[2, 'class'], [3, 'not_an_owner'], [4, 'escaped_comment'], [5, 'escape']],
            Read::skipped($read),
        );
        $reason = $read->skipped()[1]->reason();
        self::assertSame(Skip::NotAnOwner, $reason->skip());
        self::assertSame('plain', $reason->said());
        self::assertNull($reason->number());
    }

    public function testOnGitLabEverySectionAppliesAndItsLastMatchingEntryWins(): void
    {
        $read = Read::file(Forge::GitLab, self::GITLAB);
        self::assertSame(
            ['@database-team', '@docs-team', '@general-approvers'],
            Read::owners($read, ['model/db/CHANGELOG.txt']),
        );
        self::assertSame(['Database', 'Documentation'], Read::sections($read, ['model/db/CHANGELOG.txt']));
        self::assertSame(['@docs-team', '@general-approvers'], Read::owners($read, ['model/db/database-setup.md']));
        self::assertSame(['Database'], Read::sections($read, ['model/db/database-setup.md']));
        self::assertSame(['@general-approvers'], Read::owners($read, ['src/main.rs']));
        self::assertSame([], Read::sections($read, ['src/main.rs']));
        self::assertSame([], Read::skipped($read));
        $rule = $read->owners('model/db/x')->rules()[1];
        self::assertSame([10, true, 2], [$rule->line(), $rule->optional(), $rule->approvals()]);
        self::assertSame(
            [['codeowners', false], ['Documentation', false], ['Database', true]],
            array_map(
                static fn(Section $section): array => [$section->name(), $section->optional()],
                $read->sections(),
            ),
        );
    }

    public function testGitLabCombinesSectionsByNameIgnoringCaseKeepingTheFirstCase(): void
    {
        $read = Read::file(
            Forge::GitLab,
            "[Documentation]\nREADME.md @docs\n[Database]\nREADME.md @database\n[DOCUMENTATION]\nREADME.md @docs2\n",
        );
        self::assertSame(['@database', '@docs2'], Read::owners($read, ['README.md']));
        self::assertSame(['Database', 'Documentation'], Read::sections($read, ['README.md']));
        self::assertSame([[2, 'replaced']], Read::skipped($read));
        self::assertSame(6, $read->skipped()[0]->reason()->number());
    }

    public function testAGitLabExemptionTakesAPathOutOfItsOwnSectionAlone(): void
    {
        $read = Read::file(Forge::GitLab, "* @g\n[Docs]\n*.md @a\n!docs/x.md\n[Other]\n!y.md\n*.md @b\n");
        self::assertSame(['@b', '@g'], Read::owners($read, ['docs/x.md']));
        self::assertSame(['Other'], Read::sections($read, ['docs/x.md']));
        self::assertSame(['@a', '@g'], Read::owners($read, ['y.md']));
        self::assertSame(['Docs'], Read::sections($read, ['y.md']));
        self::assertSame(['@a', '@b', '@g'], Read::owners($read, ['z.md']));
        $exemption = $read->rules()[2];
        self::assertTrue($exemption->negated());
        self::assertSame('docs/x.md', $exemption->pattern());
        self::assertSame([], $exemption->owners());
    }

    public function testAGitLabHeadingNamedCodeownersGoesOnWithTheDefaultSection(): void
    {
        $read = Read::file(Forge::GitLab, "* @g\n[Docs]\n* @d\n[CodeOwners]\n* @h\n[ ]\n* @s\n[Name][@owner] @x\n* \n");
        self::assertSame(['@d', '@h', '@s'], Read::owners($read, ['x']));
        self::assertSame([' ', 'Docs', 'Name'], Read::sections($read, ['x']));
        self::assertSame([[1, 'replaced']], Read::skipped($read));
        $named = Read::file(Forge::GitLab, "[Name][@owner] @x\nx\n");
        self::assertSame([], Read::owners($named, ['x']));
        self::assertSame(['Name'], Read::sections($named, ['x']));
    }

    public function testAFirstGitLabHeadingIsNamedAsWrittenWhileTheDefaultSectionIsTheLast(): void
    {
        $read = Read::file(Forge::GitLab, "* @g\n[CODEOWNERS]\n* @first\n[Codeowners]\n* @again\n");
        self::assertSame(
            ['codeowners', 'CODEOWNERS'],
            array_map(static fn(Section $section): string => $section->name(), $read->sections()),
        );
        self::assertSame(['@again', '@first'], Read::owners($read, ['x']));
        self::assertSame([[1, 'replaced']], Read::skipped($read));
    }

    public function testGitLabReadsEntriesAfterABrokenHeadingAsThePreviousSections(): void
    {
        $read = Read::file(
            Forge::GitLab,
            "[Docs] @d\ndocs/\n[Broken\nREADME.md\nnone/ plain\npath\\ with\\ spaces/*.md @s\n",
        );
        self::assertSame(['@d'], Read::owners($read, ['README.md']));
        self::assertSame(['Docs'], Read::sections($read, ['README.md']));
        self::assertSame([], Read::owners($read, ['none/x']));
        self::assertSame(['@s'], Read::owners($read, ['path with spaces/a.md']));
        self::assertSame([[3, 'unclosed_heading']], Read::skipped($read));
        $bare = Read::file(Forge::GitLab, "[Docs]\ndocs/\n");
        self::assertSame([], Read::owners($bare, ['docs/a']));
        self::assertSame(['Docs'], Read::sections($bare, ['docs/a']));
    }

    public function testOnForgejoEveryMatchingLineAppliesAndANegativeOneToTheRest(): void
    {
        $read = Read::file(
            Forge::Forgejo,
            ".*\\\\.go @a # a comment\ndocs/.* org/team\n!README\\\\.md b\n(x @c\nonly\nx a/b/c\nx\\{9999} @d\n",
        );
        self::assertSame(['@a', '@b'], Read::owners($read, ['x.go']));
        self::assertSame([], Read::owners($read, ['README.md']));
        self::assertSame(['@b', '@org/team'], Read::owners($read, ['docs/x']));
        self::assertSame(['@b'], Read::owners($read, ['(x', 'only', 'x']));
        self::assertSame([[4, 'regex'], [5, 'no_owner'], [6, 'no_owner'], [7, 'regex']], Read::skipped($read));
        self::assertSame([], Read::skipped(Read::file(Forge::Forgejo, " \\\n")));
    }

    public function testAForgejoExpressionCompilingPastItsBoundIsSkipped(): void
    {
        $read = Codeowners::with(Forge::Forgejo, "a{1000} @a\nb @b\n", Limits::new()->compiledLine(1024));
        self::assertSame([[1, 'compiled']], Read::skipped($read));
        self::assertSame(1024, $read->skipped()[0]->reason()->number());
        self::assertSame(['@b'], Read::owners($read, ['b']));
    }

    public function testAFilePastItsBoundsIsRefusedWhole(): void
    {
        $text = "* @a\n";
        $text .= str_repeat('#', Limits::new()->mostBytes() - \strlen($text));
        self::assertSame(['@a'], Read::owners(Read::file(Forge::GitHub, $text), ['x']));
        self::assertRefused(
            Kind::TooLong,
            3 * 1024 * 1024 + 1,
            3 * 1024 * 1024,
            static fn() => Codeowners::read(Forge::GitHub, "{$text}#"),
        );

        $lines = str_repeat("* @a\n", 4000);
        self::assertSame(['@a'], Read::owners(Read::file(Forge::GitHub, $lines), ['x']));
        self::assertRefused(
            Kind::TooManyLines,
            4001,
            4000,
            static fn() => Codeowners::read(Forge::GitHub, "{$lines}* @b\n"),
        );

        $small = Limits::new()->bytes(4)->lines(1);
        self::assertRefused(Kind::TooLong, 5, 4, static fn() => Codeowners::with(Forge::GitLab, "* @a\n", $small));
        self::assertSame([], Codeowners::with(Forge::GitLab, '*', $small)->skipped());
        $one = Limits::new()->lines(1);
        self::assertCount(1, Codeowners::with(Forge::GitLab, "* @a\n", $one)->rules());
        self::assertRefused(Kind::TooManyLines, 2, 1, static fn() => Codeowners::with(Forge::GitLab, "* @a\n\n", $one));
    }

    public function testALineIsReadUpToItsMostBytesOnEveryForge(): void
    {
        $limits = Limits::new()->lineBytes(8);
        foreach ([
            [Forge::GitHub, '*.rs  @a', '*.rs   @b'],
            [Forge::GitLab, '*.rs  @a', '*.rs   @b'],
            [Forge::Forgejo, 'x.rs  @a', 'x.rs   @b'],
        ] as [$forge, $most, $past]) {
            $read = Codeowners::with($forge, "{$most}\n{$past}\n", $limits);
            self::assertSame([[2, 'too_long']], Read::skipped($read), $forge->name());
            self::assertSame(9, $read->skipped()[0]->reason()->number());
            self::assertCount(1, $read->rules(), $forge->name());
        }
    }

    public function testALineNamesAtMostItsOwnersOnEveryForge(): void
    {
        $limits = Limits::new()->owners(2);
        foreach ([[Forge::GitHub, '*'], [Forge::GitLab, '*'], [Forge::Forgejo, '.*']] as [$forge, $pattern]) {
            $read = Codeowners::with($forge, "{$pattern} @a @b\n{$pattern} @a @b @c\n", $limits);
            self::assertSame([[2, 'too_many_owners']], Read::skipped($read), $forge->name());
            self::assertSame(3, $read->skipped()[0]->reason()->number());
            self::assertSame(['@a', '@b'], Read::owners($read, ['x']), $forge->name());
        }
        self::assertSame([], Read::skipped(Codeowners::with(Forge::GitHub, "* @a @b # @c @d\n", $limits)));
        $heading = Codeowners::with(Forge::GitLab, "[A] @a @b @c\n* \n", $limits);
        self::assertSame([[1, 'too_many_owners']], Read::skipped($heading));
        self::assertSame([], Read::owners($heading, ['x']));
        // GitLab finds owners anywhere, so they are counted as found: one word may name several,
        // and a name written twice is one owner.
        $worded = Codeowners::with(Forge::GitLab, "* @a/@b\n* @a @a @a\n", $limits);
        self::assertSame([[1, 'too_many_owners']], Read::skipped($worded));
        self::assertSame(3, $worded->skipped()[0]->reason()->number());
        self::assertSame(['@a'], Read::owners($worded, ['x']));
        self::assertSame(
            [[1, 'too_many_owners']],
            Read::skipped(Codeowners::with(Forge::GitLab, "[A] @a/@b\n* \n", $limits)),
        );
    }

    public function testAPathPastItsMostBytesIsNotAskedAbout(): void
    {
        $read = Read::file(Forge::GitHub, "* @a\n");
        $most = Limits::new()->mostPathBytes();
        self::assertSame(['@a'], Read::owners($read, [str_repeat('x', $most)]));
        self::assertRefused(
            Kind::PathTooLong,
            $most + 1,
            $most,
            static fn() => $read->owners(str_repeat('x', $most + 1)),
        );
        $empty = Read::file(Forge::GitHub, "# nothing\n\n");
        self::assertSame([], $empty->owners('x')->rules());
        self::assertSame([], $empty->rules());
        self::assertSame([], Read::file(Forge::Forgejo, '')->owners('x')->rules());
    }

    public function testAnOwnershipNamesEachOwnerOnceInTheOrderItsRulesNameThem(): void
    {
        $ownership = Read::file(Forge::Forgejo, "a.* @x @y\n.*b @y @z @x\n")->owners('ab');
        self::assertSame(
            ['@x', '@y', '@z'],
            array_map(static fn(Owner $owner): string => (string) $owner, $ownership->owners()),
        );
        self::assertSame([1, 2], Read::lines($ownership->rules()));
    }

    public function testAFileOrAPathThatIsNoUtf8IsReadWithEachBrokenSequenceReplaced(): void
    {
        $read = Read::file(Forge::GitHub, "caf\xE9 @a\n* b\xFF\n");
        self::assertSame([[2, 'not_an_owner']], Read::skipped($read));
        self::assertSame("caf\u{FFFD}", $read->rules()[0]->pattern());
        self::assertSame(['@a'], Read::owners($read, ["caf\xE9"]));
        self::assertSame(['@a'], Read::owners($read, ["caf\u{FFFD}"]));
        self::assertSame("b\u{FFFD}", $read->skipped()[0]->reason()->said());
    }

    public function testAnOwnerIsTheSameOwnerOnlyOfTheSameKindAndWrittenTheSame(): void
    {
        $owner = new Owner(OwnerKind::Name, '@a');
        self::assertTrue($owner->equals(new Owner(OwnerKind::Name, '@a')));
        self::assertFalse($owner->equals(new Owner(OwnerKind::User, '@a')));
        self::assertFalse($owner->equals(new Owner(OwnerKind::Name, '@b')));
        self::assertSame('name', $owner->kind());
        self::assertSame('@a', $owner->text());
    }

    public function testEveryReasonSaysWhyInASentenceAndQuotesNoPattern(): void
    {
        foreach ([
            [new Reason(Skip::TooLong, 9), 'it is 9 bytes long, more than is read'],
            [new Reason(Skip::TooManyOwners, 3), 'it names 3 owners, more than are read'],
            [new Reason(Skip::Negated), 'GitHub does not read a pattern starting with `!`'],
            [new Reason(Skip::EscapedComment), 'GitHub does not read a pattern starting with `\#`'],
            [new Reason(Skip::Bracket), 'GitHub does not read `[ ]` in a pattern'],
            [new Reason(Skip::Escape), 'GitHub does not read `\` in a pattern'],
            [new Reason(Skip::NoPath), 'the pattern names no path, or holds `//`'],
            [
                new Reason(Skip::NotAnOwner, said: "a\nb"),
                '`a\nb` is no owner GitHub reads: write @login, @org/team or an email address',
            ],
            [new Reason(Skip::NoOwner), 'it names no owner Forgejo reads'],
            [new Reason(Skip::UnclosedHeading), 'its section heading never closes with `]`'],
            [
                new Reason(Skip::Replaced, 4),
                'line 4 writes the same pattern in the same section, and GitLab keeps only the last',
            ],
            [new Reason(Skip::Regex, said: "a\tb"), 'its pattern is no regular expression that is read: a\tb'],
            [new Reason(Skip::Compiled, 7), 'its pattern compiles to more than 7 bytes'],
            [new Reason(Skip::PatternTooLong), 'its pattern is longer than a glob holds'],
            [
                new Reason(Skip::EndsReading),
                'it is 64 KiB or longer, and Forgejo reads neither it nor any line after it',
            ],
        ] as [$reason, $sentence]) {
            self::assertSame($sentence, (string) $reason, $reason->kind());
        }
        self::assertCount(15, Skip::cases());
        $skipped = new Skipped(2, new Reason(Skip::PatternTooLong));
        self::assertSame('pattern_too_long', $skipped->reason()->kind());
        self::assertSame('line 2 is skipped: its pattern is longer than a glob holds', (string) $skipped);
        // Quoted as Rust's `str::escape_debug` quotes: a combining mark is escaped only first.
        $escaped = new Reason(Skip::Regex, said: "\u{301}\u{1b}[31mred\u{7f}\u{200b}\\'\"é\0\u{301}");
        self::assertSame(
            "its pattern is no regular expression that is read: "
                . "\\u{301}\\u{1b}[31mred\\u{7f}\\u{200b}\\\\\\'\\\"é\\0\u{301}",
            (string) $escaped,
        );
    }

    public function testTheDefaultLimitsAreTheNewOnesAndEachIsSetAlone(): void
    {
        $limits = Limits::new();
        self::assertEquals(new Limits(), $limits);
        self::assertSame(
            [3 * 1024 * 1024, 4000, 4096, 100, 4096, 256 * 1024, 16 * 1024 * 1024],
            [
                $limits->mostBytes(),
                $limits->mostLines(),
                $limits->mostLineBytes(),
                $limits->mostOwners(),
                $limits->mostPathBytes(),
                $limits->mostCompiledLine(),
                $limits->mostCompiled(),
            ],
        );
        $set = $limits->bytes(1)->lines(2)->lineBytes(3)->owners(4)->pathBytes(5)->compiledLine(6)->compiled(7);
        self::assertSame(
            [1, 2, 3, 4, 5, 6, 7],
            [
                $set->mostBytes(),
                $set->mostLines(),
                $set->mostLineBytes(),
                $set->mostOwners(),
                $set->mostPathBytes(),
                $set->mostCompiledLine(),
                $set->mostCompiled(),
            ],
        );
        self::assertSame(4000, $limits->mostLines());
    }

    public function testEachErrorSaysWhatItMeansAndWhatToDo(): void
    {
        $code = Code::declare('https://acme.example/errors', 'ACME-9', 422, 'No owners', 'Look at the file.');
        $larger = 'The file is larger in one place than this application reads.';
        foreach ([
            [
                new CodeownersError(Kind::TooLong, 8, 9),
                'The CODEOWNERS file cannot be read.',
                $larger,
                'Check that it is the file you meant, and split it if it is.',
                'the file is 9 bytes long, and at most 8 are read',
            ],
            [
                new CodeownersError(Kind::TooManyLines, 8, 9),
                'The CODEOWNERS file cannot be read.',
                $larger,
                'Check that it is the file you meant, and split it if it is.',
                'the file has 9 lines, and at most 8 are read',
            ],
            [
                new CodeownersError(Kind::Compiled, 8),
                "The CODEOWNERS file's patterns cannot be read together.",
                $larger,
                'Write fewer or simpler patterns, or raise the limit if the file is the one you meant.',
                "the file's expressions compile to more than 8 bytes together",
            ],
            [
                new CodeownersError(Kind::PathTooLong, 8, 9),
                'The path is longer than its owners are looked for.',
                'No owners were looked for, so none were named.',
                'Check that the path is one in the repository, or raise the limit if it is.',
                'the path is 9 bytes long, and at most 8 are read',
            ],
        ] as [$error, $what, $means, $todo, $message]) {
            $problem = $error->explain($code);
            self::assertSame($code, $problem->code);
            self::assertSame($what, $problem->what, $error->kind());
            self::assertSame($means, $problem->means, $error->kind());
            self::assertSame($todo, $problem->todo, $error->kind());
            self::assertSame($message, $error->getMessage());
            self::assertSame($message, $problem->detail);
            self::assertSame($error->reason->value, $error->kind());
            self::assertSame($error->reason, $error->reason());
        }
    }

    public function testEachForgeLooksInItsOwnPlacesInItsOwnOrderAndIsShownByItsOwnSpelling(): void
    {
        self::assertSame(['.github/CODEOWNERS', 'CODEOWNERS', 'docs/CODEOWNERS'], Forge::GitHub->places());
        self::assertSame(['CODEOWNERS', 'docs/CODEOWNERS', '.gitlab/CODEOWNERS'], Forge::GitLab->places());
        self::assertSame(
            ['CODEOWNERS', 'docs/CODEOWNERS', '.gitea/CODEOWNERS', '.forgejo/CODEOWNERS'],
            Forge::Forgejo->places(),
        );
        self::assertSame(
            ['GitHub', 'GitLab', 'Forgejo'],
            array_map(static fn(Forge $forge): string => $forge->spelt(), Forge::cases()),
        );
        self::assertSame(
            ['github', 'gitlab', 'forgejo'],
            array_map(static fn(Forge $forge): string => $forge->name(), Forge::cases()),
        );
        self::assertSame(Forge::GitLab, Forge::named('gitlab'));
        self::assertNull(Forge::named('GitLab'));
    }

    /** @param callable(): mixed $read */
    private static function assertRefused(Kind $kind, int $found, int $most, callable $read): void
    {
        try {
            $read();
        } catch (CodeownersError $error) {
            self::assertSame([$kind, $found, $most], [$error->reason, $error->found, $error->most]);

            return;
        }
        self::fail("{$kind->value} is not refused");
    }
}
