<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Problem;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Nothing a class of `Lunarlight\Problem\` holds can be printed (AGENTS.md rule 3), as
 * {@see Printing::showsNothing()} prints it, and NothingPrintsTest holds every class the extension
 * registers to a test of its component. The credentials here are made up, and spelled in two halves
 * so that no scanner reads them as real ones.
 */
final class ProblemPrintsNothingTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /**
     * Every class of `Lunarlight\Problem\` the extension registers objects of, each made holding a
     * credential wherever it can hold one, with the text it holds that nothing may show; or `null`
     * for a class that has static methods alone, of which no object is made.
     *
     * @return array<string, array{(Closure(): object)|null, string}>
     */
    public static function made(): array
    {
        return [
            Problem\Code::class => [static fn(): object => self::code(), self::SHOWN],
            Problem\Problem::class => [static fn(): object => self::problem(), self::SHOWN],
            Problem\Remedy::class => [
                static fn(): object => new Problem\Remedy('Wait.', 'token=' . self::SECRET),
                self::SHOWN,
            ],
            Problem\Step::class => [
                static fn(): object => new Problem\Step('mail', Problem\Came::NotReached),
                self::SHOWN,
            ],
            Problem\Repeated::class => [
                static fn(): object => Problem\Repeated::folded([self::problem(), self::problem()])[0],
                self::SHOWN,
            ],
            Problem\Retry::class => [static fn(): object => new Problem\Retry(), self::SHOWN],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string $held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, $held);
    }

    /** A problem code, as an application declares one. */
    private static function code(): Problem\Code
    {
        return Problem\Code::declare('ACME_E0001', 503, 'Closed', 'Wait.', 'https://acme.example/errors');
    }

    /** A problem whose detail holds the credential, which it withholds. */
    private static function problem(): Problem\Problem
    {
        return new Problem\Problem(self::code(), 'The bank did not answer.', 'm', 't')->withDetail(self::SECRET);
    }
}
