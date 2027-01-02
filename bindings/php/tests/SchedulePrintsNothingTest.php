<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use Lunarlight\Schedule;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Nothing a class of `Lunarlight\Schedule\` holds can be printed (AGENTS.md rule 3), as
 * {@see Printing::showsNothing()} prints it, and NothingPrintsTest holds every class the extension
 * registers to a test of its component. The credentials here are made up, and spelled in two halves
 * so that no scanner reads them as real ones.
 */
final class SchedulePrintsNothingTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /**
     * Every class of `Lunarlight\Schedule\` the extension registers objects of, each made holding a
     * credential wherever it can hold one, with the text it holds that nothing may show; or `null`
     * for a class that has static methods alone, of which no object is made.
     *
     * @return array<string, array{0: (Closure(): object)|null, 1?: string}>
     */
    public static function made(): array
    {
        return [
            // An expression, a window and a refusal hold numbers and a zone, never the text
            Schedule\ScheduleError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Schedule\Cron::parse(self::SECRET)),
                self::SHOWN,
            ],
            Schedule\Wall::class => [static fn(): object => new Schedule\Wall(2026, 1, 1, 0, 0)],
            Schedule\Cron::class => [static fn(): object => Schedule\Cron::parse('@daily'), self::SHOWN],
            Schedule\Schedule::class => [
                static fn(): object => new Schedule\Schedule(Schedule\Cron::parse('@daily'), 'UTC'),
                self::SHOWN,
            ],
            Schedule\Interval::class => [static fn(): object => new Schedule\Interval(15), self::SHOWN],
            Schedule\Fires::class => [
                static fn(): object => new Schedule\Schedule(Schedule\Cron::parse('@daily'), 'UTC')
                    ->fires(new DateTimeImmutable('2026-01-01T00:00:00Z')),
                self::SHOWN,
            ],
            Schedule\Stretch::class => [
                static fn(): object => new Schedule\Stretch(new DateTimeImmutable(), new DateTimeImmutable()),
                self::SHOWN,
            ],
            Schedule\Quiet::class => [static fn(): object => Schedule\Quiet::parse('22:00-07:00', 'UTC'), self::SHOWN],
            Schedule\Days::class => [static fn(): object => Schedule\Days::every(), self::SHOWN],
            Schedule\Part::class => [static fn(): object => Schedule\Part::parse('Mon 22:00-07:00'), self::SHOWN],
            Schedule\Weekly::class => [
                static fn(): object => Schedule\Weekly::parse('Mon-Fri 22:00-07:00; Sat-Sun', 'UTC'),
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
}
