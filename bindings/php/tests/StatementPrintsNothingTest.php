<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Statement;
use Lunarlight\Tests\Support\Files;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Tests\Support\Vector;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Nothing a class of `Lunarlight\Statement\` holds can be printed (AGENTS.md rule 3), as
 * {@see Printing::showsNothing()} prints it, and NothingPrintsTest holds every class the extension
 * registers to a test of its component. The credentials here are made up, and spelled in two halves
 * so that no scanner reads them as real ones.
 */
final class StatementPrintsNothingTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /**
     * Every class of `Lunarlight\Statement\` the extension registers objects of, each made holding
     * a credential wherever it can hold one, with the text it holds that nothing may show; or
     * `null` for a class that has static methods alone, of which no object is made.
     *
     * @return array<string, array{(Closure(): object)|null, string}>
     */
    public static function made(): array
    {
        return [
            Statement\Options::class => [
                static fn(): object => new Statement\Options(2026, ['bytes' => 4096]),
                self::SHOWN,
            ],
            Statement\Reader::class => [null, self::SHOWN],
            Statement\Statement::class => [
                static function (): object {
                    $path = Files::repository('vectors/statement/camt/batch.json');
                    $input = Vector::read($path)->input;
                    $bytes = Files::read(\dirname($path) . '/' . $input->text('file'));

                    return Statement\Reader::read($bytes, new Statement\Options(2026), Statement\Format::Camt053)[0];
                },
                // The account the statement is of.
                'NL45LUNA0000000001',
            ],
            Statement\Unreadable::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Statement\Reader::read(
                        '<' . self::SECRET,
                        new Statement\Options(2026),
                        Statement\Format::Camt053,
                    ),
                ),
                self::SHOWN,
            ],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string $held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, $held);
    }
}
