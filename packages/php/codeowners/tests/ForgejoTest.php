<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners\Tests;

use Lunarlight\Codeowners\Codeowners;
use Lunarlight\Codeowners\CodeownersError;
use Lunarlight\Codeowners\Forge;
use Lunarlight\Codeowners\Internal\Forgejo;
use Lunarlight\Codeowners\Kind;
use Lunarlight\Codeowners\Limits;
use PHPUnit\Framework\TestCase;

/** A file as Forgejo reads it: its words, its owners, and its expressions read together. */
final class ForgejoTest extends TestCase
{
    /** The example of "Review requests and code owners" in Forgejo's documentation. */
    private const string DOCUMENTED = <<<'TEXT'
        # Request review from User001 whenever anything in `src` changes
        src/.* @User001

        # Request review from the editors team in MyOrg whenever anything
        # in `docs` changes
        docs/.* @MyOrg/editors

        # Request review from User002 whenever anything but `README.md` changes
        !README\.md User002

        TEXT;

    public function testWordsSplitAtUnescapedSpacesAndTabsDroppingEachBackslash(): void
    {
        self::assertSame(['a b', '@x'], Forgejo::words('a\ b @x # c'));
        self::assertSame(['#x', '@y'], Forgejo::words('\#x @y'));
        self::assertSame(['a'], Forgejo::words('a\\'));
        self::assertSame([], Forgejo::words('#'));
        self::assertSame(['a', '@x'], Forgejo::words("  a\t\t@x  "));
        self::assertSame(['a\.go', '@x'], Forgejo::words('a\\\.go @x'));
        self::assertSame(['a'], Forgejo::words('a#b @x'));
        self::assertSame(['a', '@x'], Forgejo::words("\u{a0}a @x\u{a0}"));
        self::assertSame(["a\u{b}b", '@x'], Forgejo::words("a\u{b}b @x"));
    }

    public function testForgejoReadsLoginsAndTeamsWithOrWithoutAnAt(): void
    {
        foreach ([
            ['user', 'user', '@user'],
            ['@user', 'user', '@user'],
            ['org/team', 'team', '@org/team'],
            ['@org/team', 'team', '@org/team'],
        ] as [$word, $kind, $text]) {
            $owner = Forgejo::owner($word);
            self::assertSame([$kind, $text], [$owner?->kind(), $owner?->text()], $word);
        }
        foreach (['a/b/c', '@', 'a@b', '/t', 'o/', '@@a', ''] as $word) {
            self::assertNull(Forgejo::owner($word), $word);
        }
    }

    public function testForgejoOwnsEachPathOfItsOwnExampleAsForgejoReadsIt(): void
    {
        $read = Read::file(Forge::Forgejo, self::DOCUMENTED);
        self::assertSame([], Read::skipped($read));
        self::assertSame(['@User001', '@User002'], Read::owners($read, ['src/main.go']));
        self::assertSame(['@MyOrg/editors', '@User002'], Read::owners($read, ['docs/a.md']));
        self::assertSame([], Read::owners($read, ['README.md']));
        self::assertSame(['@User002'], Read::owners($read, ['x/src/a']));
        // The `\` before the `.` is dropped as the line is split, so the `.` is any character, as
        // Forgejo reads it.
        self::assertSame([], Read::owners($read, ['READMExmd']));
        self::assertSame('README.md', $read->rules()[2]->pattern());
        self::assertTrue($read->rules()[2]->negated());
    }

    public function testForgejoAnchorsItsExpressionUngrouped(): void
    {
        $read = Read::file(Forge::Forgejo, "a|b @x\n");
        self::assertSame(['@x'], Read::owners($read, ['axx']));
        self::assertSame(['@x'], Read::owners($read, ['xxb']));
        self::assertSame([], Read::owners($read, ['xbx']));
        $escaped = Read::file(Forge::Forgejo, "a\\\\ @x\n");
        self::assertSame('a\\', $escaped->rules()[0]->pattern());
        self::assertSame(['@x'], Read::owners($escaped, ['a$']));
        self::assertSame([], Read::owners($escaped, ['a\\']));
    }

    public function testForgejoStopsReadingAtALineOfSixtyFourKibibytes(): void
    {
        $long = str_repeat('a', Forgejo::MOST_SCANNED);
        $limits = Limits::new()->lineBytes(PHP_INT_MAX);
        $read = Codeowners::with(Forge::Forgejo, ".* @a\n{$long} @b\nb @c\n", $limits);
        self::assertSame([[2, 'ends_reading']], Read::skipped($read));
        self::assertSame(['@a'], Read::owners($read, ['b']));
        $spaces = str_repeat(' ', Forgejo::MOST_SCANNED - 1 - \strlen('b @c'));
        $read = Codeowners::with(Forge::Forgejo, "b{$spaces} @c\n", $limits);
        self::assertSame([], Read::skipped($read));
        self::assertSame(['@c'], Read::owners($read, ['b']));
    }

    public function testExpressionsCompilingPastTheirBoundTogetherAreRefusedWhole(): void
    {
        $line = "\\\\w{2} @a\n";
        self::assertSame(['@a'], Read::owners(Read::file(Forge::Forgejo, str_repeat($line, 2)), ['ab']));
        try {
            Codeowners::with(Forge::Forgejo, str_repeat($line, 400), Limits::new()->compiled(4096));
            self::fail('the expressions are read together');
        } catch (CodeownersError $error) {
            self::assertSame([Kind::Compiled, 4096, null], [$error->reason, $error->most, $error->found]);
        }
    }

    public function testARegularExpressionRustRefusesPastWhatGoDoesIsSkippedWithItsReason(): void
    {
        $deep = str_repeat('(', 300) . 'a' . str_repeat(')', 300) . " @x\n";
        $read = Read::file(Forge::Forgejo, $deep);
        self::assertSame([[1, 'regex']], Read::skipped($read));
        self::assertSame(
            'exceed the maximum number of nested parentheses/brackets (250)',
            $read->skipped()[0]->reason()->said(),
        );
        $refused = Read::file(Forge::Forgejo, "a** @x\n");
        self::assertSame('invalid nested repetition operator: `*`', $refused->skipped()[0]->reason()->said());
    }

    public function testALineNamingOnlyWhatIsNoOwnerNamesNone(): void
    {
        $read = Read::file(Forge::Forgejo, "x a/b/c @ \n.* @a\n");
        self::assertSame([[1, 'no_owner']], Read::skipped($read));
        self::assertSame(['@a'], Read::owners($read, ['x']));
    }
}
