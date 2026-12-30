<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Problem;
use Lunarlight\Tests\Support\Refusing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * No refusal of `Lunarlight\Problem\` shows a credential it was handed (AGENTS.md rule 3): neither
 * its message, nor its trace, nor the arguments of the extension's frames in it, as
 * {@see Refusing::showsNothing()} reads them. The credentials here are made up, and spelled in two
 * halves so that no scanner reads them as real ones.
 */
final class ProblemNoTraceShowsTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no refusal may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** @return array<string, array{Closure(): mixed}> */
    public static function refusals(): array
    {
        return [
            'a problem told to wait less than nothing' => [static fn(): mixed => self::problem()->withRetryAfter(-1)],
        ];
    }

    /** @param Closure(): mixed $refused */
    #[DataProvider('refusals')]
    public function testNoTraceShowsWhatItWasHanded(Closure $refused): void
    {
        Refusing::showsNothing($refused, self::SECRET, self::SHOWN);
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
