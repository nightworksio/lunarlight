<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Schedule;
use Lunarlight\Tests\Support\Refusing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * No refusal of `Lunarlight\Schedule\` shows a credential it was handed (AGENTS.md rule 3): neither
 * its message, nor its trace, nor the arguments of the extension's frames in it, as
 * {@see Refusing::showsNothing()} reads them. The credentials here are made up, and spelled in two
 * halves so that no scanner reads them as real ones.
 */
final class ScheduleNoTraceShowsTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no refusal may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** @return array<string, array{Closure(): mixed}> */
    public static function refusals(): array
    {
        return [
            'an expression that is no schedule' => [static fn(): mixed => Schedule\Cron::parse(self::SECRET)],
            'a window that is no window' => [static fn(): mixed => Schedule\Quiet::parse(self::SECRET, 'UTC')],
            'days that are no days' => [static fn(): mixed => Schedule\Days::parse(self::SECRET)],
            'a part that is no part' => [static fn(): mixed => Schedule\Part::parse(self::SECRET)],
            'a weekly window that is none' => [static fn(): mixed => Schedule\Weekly::parse(self::SECRET, 'UTC')],
        ];
    }

    /** @param Closure(): mixed $refused */
    #[DataProvider('refusals')]
    public function testNoTraceShowsWhatItWasHanded(Closure $refused): void
    {
        Refusing::showsNothing($refused, self::SECRET, self::SHOWN);
    }
}
