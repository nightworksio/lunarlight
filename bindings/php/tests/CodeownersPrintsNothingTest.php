<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Codeowners;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Nothing a class of `Lunarlight\Codeowners\` holds can be printed (AGENTS.md rule 3), as
 * {@see Printing::showsNothing()} prints it, and NothingPrintsTest holds every class the extension
 * registers to a test of its component. The credentials here are made up, and spelled in two halves
 * so that no scanner reads them as real ones.
 */
final class CodeownersPrintsNothingTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /**
     * Every class of `Lunarlight\Codeowners\` the extension registers objects of, each made holding
     * a credential wherever it can hold one, with the text it holds that nothing may show; or
     * `null` for a class that has static methods alone, of which no object is made.
     *
     * @return array<string, array{0: (Closure(): object)|null, 1?: string}>
     */
    public static function made(): array
    {
        return [
            // A file names paths and people, and is shown as it is; a refusal holds numbers
            Codeowners\Limits::class => [static fn(): object => new Codeowners\Limits()],
            Codeowners\Codeowners::class => [static fn(): object => self::owned(), self::SHOWN],
            Codeowners\Rule::class => [static fn(): object => self::owned()->rules()[0], self::SHOWN],
            Codeowners\Section::class => [static fn(): object => self::owned()->sections()[0], self::SHOWN],
            Codeowners\Skipped::class => [static fn(): object => self::owned()->skipped()[0], self::SHOWN],
            Codeowners\Ownership::class => [static fn(): object => self::owned()->owners('a.md'), self::SHOWN],
            Codeowners\Owner::class => [
                static fn(): object => self::owned()->owners('a.md')->owners()[0],
                self::SHOWN,
            ],
            Codeowners\CodeownersError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => new Codeowners\Codeowners(
                    Codeowners\Forge::GitHub,
                    self::SECRET,
                    new Codeowners\Limits()->bytes(1),
                )),
                self::SHOWN,
            ],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string ...$held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, ...$held);
    }

    /** A CODEOWNERS file of a section, with a line that another replaces. */
    private static function owned(): Codeowners\Codeowners
    {
        return new Codeowners\Codeowners(Codeowners\Forge::GitLab, "[Docs]\n*.md @one\n*.md @two\n");
    }
}
