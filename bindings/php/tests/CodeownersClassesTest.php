<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Codeowners\Codeowners;
use Lunarlight\Codeowners\CodeownersError;
use Lunarlight\Codeowners\Forge;
use Lunarlight\Codeowners\Limits;
use Lunarlight\Codeowners\Owner;
use Lunarlight\Codeowners\OwnerKind;
use Lunarlight\Codeowners\Reason;
use Lunarlight\Codeowners\SkippedReason;
use Lunarlight\Problem\Code;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;
use ValueError;

/**
 * The extension's codeowners classes beyond what the vectors ask: the owners of a path as PHP reads
 * them, why a line is skipped in words, the limits, and what a refusal holds.
 */
final class CodeownersClassesTest extends TestCase
{
    public function testTheOwnersOfAPathAreThoseOfTheRuleThatDecides(): void
    {
        $read = new Codeowners(Forge::GitHub, "* @octocat\n*.js @acme/web docs@example.com\n!/secret/ @nobody\n");
        $ownership = $read->owners('src/app.js');
        self::assertSame(['@acme/web', 'docs@example.com'], array_map(strval(...), $ownership->owners()));
        self::assertSame('*.js', $ownership->rules()[0]->pattern);
        self::assertSame(
            [OwnerKind::Team, OwnerKind::Email],
            array_map(static fn(Owner $owner): OwnerKind => $owner->kind, $ownership->owners()),
        );
        [$skipped] = $read->skipped();
        self::assertSame([3, SkippedReason::Negated, null], [$skipped->line, $skipped->reason, $skipped->by]);
        self::assertSame('GitHub does not read a pattern starting with `!`', $skipped->because);
        self::assertSame([], $read->sections());
        self::assertNull($read->rules()[0]->section);
    }

    public function testALineThatIsReplacedSaysByWhich(): void
    {
        $read = new Codeowners(Forge::GitLab, "[Docs]\n*.md @one\n*.md @two\n");
        [$skipped] = $read->skipped();
        self::assertSame([2, SkippedReason::Replaced, 3], [$skipped->line, $skipped->reason, $skipped->by]);
        self::assertSame('Docs', $read->rules()[0]->section);
    }

    public function testEachForgeLooksForItsFileInItsOwnPlaces(): void
    {
        self::assertSame(
            ['.github/CODEOWNERS', 'CODEOWNERS', 'docs/CODEOWNERS'],
            Codeowners::places(Forge::GitHub),
        );
        self::assertSame('.gitlab/CODEOWNERS', Codeowners::places(Forge::GitLab)[2]);
        self::assertSame('.forgejo/CODEOWNERS', Codeowners::places(Forge::Forgejo)[3]);
    }

    public function testTheLimitsAreTheReadersOwnUntilTheyAreSet(): void
    {
        $own = new Limits();
        self::assertSame(
            [
                Limits::MOST_BYTES, Limits::MOST_LINES, Limits::MOST_LINE_BYTES, Limits::MOST_PATTERN_BYTES,
                Limits::MOST_OWNERS, Limits::MOST_PATH_BYTES, Limits::MOST_COMPILED_LINE, Limits::MOST_COMPILED,
            ],
            self::most($own),
        );
        $set = $own->bytes(1)->lines(2)->lineBytes(3)->patternBytes(4)->owners(5)->pathBytes(6)->compiledLine(7)
            ->compiled(8);
        self::assertSame([1, 2, 3, 4, 5, 6, 7, 8], self::most($set));
        $below = Printing::thrown(static fn(): mixed => new Limits()->lines(-1));
        self::assertSame(ValueError::class, $below::class);
    }

    /** @return array<string, array{Forge, Limits, Reason, ?int, int, string}> */
    public static function refused(): array
    {
        return [
            'too many bytes' => [
                Forge::GitHub, new Limits()->bytes(8), Reason::TooLong, 9, 8,
                'the file is 9 bytes long, and at most 8 are read',
            ],
            'too many lines' => [
                Forge::GitLab, new Limits()->lines(0), Reason::TooManyLines, 1, 0,
                'the file has 1 line, and at most 0 are read',
            ],
            'expressions too large' => [
                Forge::Forgejo, new Limits()->compiled(1), Reason::Compiled, null, 1,
                'the file\'s expressions compile to more than 1 byte together',
            ],
        ];
    }

    #[DataProvider('refused')]
    public function testAFilePastItsLimitsIsRefusedWhole(
        Forge $forge,
        Limits $limits,
        Reason $reason,
        ?int $found,
        int $most,
        string $said,
    ): void {
        $refused = Printing::thrown(static fn(): mixed => new Codeowners($forge, "a.* @one\n", $limits));
        self::assertInstanceOf(CodeownersError::class, $refused);
        self::assertSame(RuntimeException::class, get_parent_class($refused));
        self::assertSame([$reason, $found, $most], [$refused->reason, $refused->found, $refused->most]);
        self::assertSame([$reason, $reason->value], [$refused->reason(), $refused->kind()]);
        self::assertSame($said, $refused->getMessage());
        $said = $refused->said();
        self::assertSame(
            ['codeowners.' . $reason->value, $most],
            [$said['id'] ?? null, $said['arguments']['most'] ?? null],
        );
    }

    public function testAPathTooLongIsRefusedAndExplained(): void
    {
        $read = new Codeowners(Forge::GitHub, "* @octocat\n", new Limits()->pathBytes(3));
        $refused = Printing::thrown(static fn(): mixed => $read->owners('a/bc'));
        self::assertInstanceOf(CodeownersError::class, $refused);
        self::assertSame([Reason::PathTooLong, 4, 3], [$refused->reason, $refused->found, $refused->most]);
        $code = Code::declare('OWNERS-1', 422, 'No owners', 'Fix the file.', 'https://acme.example/errors');
        $problem = $refused->explain($code);
        self::assertSame('The path is longer than its owners are looked for.', $problem->what);
        self::assertSame($refused->getMessage(), $problem->detail());
    }

    /** @return list<int> */
    private static function most(Limits $limits): array
    {
        return [
            $limits->mostBytes(), $limits->mostLines(), $limits->mostLineBytes(), $limits->mostPatternBytes(),
            $limits->mostOwners(), $limits->mostPathBytes(), $limits->mostCompiledLine(), $limits->mostCompiled(),
        ];
    }
}
