<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Doctor;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Nothing a class of `Lunarlight\Doctor\` holds can be printed (AGENTS.md rule 3), as
 * {@see Printing::showsNothing()} prints it, and NothingPrintsTest holds every class the extension
 * registers to a test of its component. The credentials here are made up, and spelled in two halves
 * so that no scanner reads them as real ones.
 */
final class DoctorPrintsNothingTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /**
     * Every class of `Lunarlight\Doctor\` the extension registers objects of, each made holding a
     * credential wherever it can hold one, with the text it holds that nothing may show; or `null`
     * for a class that has static methods alone, of which no object is made.
     *
     * @return array<string, array{0: (Closure(): object)|null, 1?: string}>
     */
    public static function made(): array
    {
        return [
            // What a check saw is behind a method, and shown with each secret in it redacted; the
            // application's own object is no property. A sentence of a check is plain, and shown.
            Doctor\Location::class => [static fn(): object => new Doctor\Location('app.toml', 9), self::SHOWN],
            Doctor\Evidence::class => [static fn(): object => self::seen(), self::SHOWN],
            Doctor\Check::class => [static fn(): object => self::checked(), self::SHOWN],
            Doctor\ExitCodes::class => [static fn(): object => Doctor\ExitCodes::graded()],
            Doctor\Report::class => [
                static fn(): object => new Doctor\Report(
                    'doctor',
                    [self::checked()],
                    '{"token":"' . self::SECRET . '"}',
                ),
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

    /** What a check saw: {@see self::SECRET} in a text. */
    private static function seen(): Doctor\Evidence
    {
        return new Doctor\Evidence('url', new SecretText(['https://h/?token=', new Secret(self::SECRET)]));
    }

    /** A check that saw it. */
    private static function checked(): Doctor\Check
    {
        return new Doctor\Check('token', 'The token', Doctor\Status::Warn, 'It is old.')->with(self::seen());
    }
}
