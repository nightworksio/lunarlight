<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Backoff\Admission;
use Lunarlight\Backoff\Backoff;
use Lunarlight\Backoff\Breaker;
use Lunarlight\Backoff\Bucket;
use Lunarlight\Backoff\Draw;
use Lunarlight\Backoff\Jitter;
use Lunarlight\Backoff\Outcome;
use Lunarlight\Backoff\Rate;
use Lunarlight\Backoff\Taken;
use Lunarlight\Backoff\Target;
use Lunarlight\Backoff\Trip;
use Lunarlight\Backoff\Turn;
use Lunarlight\Backoff\UnreadableBreaker;
use Lunarlight\Backoff\UnreadableBucket;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Nothing a class of `Lunarlight\Backoff\` holds can be printed (AGENTS.md rule 3), as
 * {@see Printing::showsNothing()} prints it, and NothingPrintsTest holds every class the extension
 * registers to a test of its component. The credentials here are made up, and spelled in two halves
 * so that no scanner reads them as real ones.
 */
final class BackoffPrintsNothingTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /**
     * Every class of `Lunarlight\Backoff\` the extension registers objects of, each made holding a
     * credential wherever it can hold one, with the text it holds that nothing may show; or `null`
     * for a class that has static methods alone, of which no object is made.
     *
     * @return array<string, array{(Closure(): object)|null, string}>
     */
    public static function made(): array
    {
        return [
            Backoff::class => [static fn(): object => Backoff::standard(), self::SHOWN],
            Jitter::class => [static fn(): object => Jitter::tenth(), self::SHOWN],
            Draw::class => [null, self::SHOWN],
            Target::class => [static fn(): object => Target::of(self::SECRET), self::SHOWN],
            Trip::class => [static fn(): object => Trip::standard(), self::SHOWN],
            Admission::class => [static fn(): object => Breaker::closed()->admit(Trip::standard()), self::SHOWN],
            Outcome::class => [static fn(): object => Outcome::failedAbout(self::SECRET), self::SHOWN],
            Breaker::class => [
                static fn(): object => Breaker::fromArray(['failures' => 1, 'trips' => 0, 'target' => 7]),
                self::SHOWN,
            ],
            UnreadableBreaker::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Breaker::fromArray([self::SECRET => 1])),
                self::SHOWN,
            ],
            Rate::class => [static fn(): object => new Rate(1000, 2), self::SHOWN],
            Taken::class => [static fn(): object => Bucket::full()->take(new Rate(1000)), self::SHOWN],
            Turn::class => [static fn(): object => Bucket::full()->turn(new Rate(1000)), self::SHOWN],
            Bucket::class => [static fn(): object => Bucket::fromArray(['full_at_ms' => 1]), self::SHOWN],
            UnreadableBucket::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Bucket::fromArray(['full_at_ms' => self::SECRET]),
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
