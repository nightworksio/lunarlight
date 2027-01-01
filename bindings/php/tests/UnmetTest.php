<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use ArgumentCountError;
use Error;
use PHPUnit\Framework\TestCase;
use Throwable;
use ValueError;

/**
 * An error no well-made call meets is made by a cold constructor where it is met, never before, so a
 * call that succeeds makes nothing of it. No call PHP can make reaches one, so a build with debug
 * assertions, the one the suite loads, carries a function that throws each by its place in a list:
 * each says what it says, as the class it is, and the list ends with `false`.
 */
final class UnmetTest extends TestCase
{
    /** The function, which a build with debug assertions carries. */
    private const string UNMET = 'Lunarlight\Native\Tests\unmet';

    /**
     * Each error, in the order the function throws them, with the component whose build carries it:
     * its class and its message, or, after `~`, words its message holds among another crate's.
     */
    private const array MADE = [
        ['webhook', Error::class, 'a test: it was asked'],
        ['statement', Error::class, 'a test: no case is "none"'],
        ['json', Error::class, 'the crate refused for a reason PHP has no case for: a kind'],
        ['webhook', Error::class, 'the call failed'],
        ['webhook', Error::class, 'the constructor was called on no object of its class'],
        ['json', ValueError::class, 'a test is a count from 0, not -1'],
        ['backoff', Error::class, 'a kept breaker is one the crate reads'],
        ['crypto', Error::class, '~the randomizer gave no bytes'],
        ['crypto', Error::class, 'the crate refused for a reason PHP has no case for: HmacSha256'],
        ['schedule', ValueError::class, '7 is no day of the week'],
        ['schedule', ValueError::class, '2026 2 30 0 0 0 is no time on a wall clock'],
        ['merge', ValueError::class, 'left has a digest for each key it holds, and no other'],
        [
            'problem',
            ValueError::class,
            '"" explains nothing; a code is letters, digits, - and _, its status is from 400 to 599,'
                . ' its exit code from 1 to 125, and its title and docs are not blank',
        ],
        ['codegen', ValueError::class, 'an indent is 0 to 255 spaces, not 256'],
        ['codegen', ValueError::class, 'a bound is a whole number from 0, not -1'],
        ['jsonld', ValueError::class, 'seconds are a count from 0, not -1'],
        ['jsonld', ValueError::class, 'nanoseconds past a second are from 0 to 999999999, not 1000000000'],
    ];

    public function testEachUnmetErrorSaysWhatItSays(): void
    {
        $expected = array_values(array_filter(
            self::MADE,
            static fn(array $made): bool => \defined('LUNARLIGHT_' . strtoupper($made[0]) . '_VERSION'),
        ));
        $thrown = self::thrown();
        self::assertCount(\count($expected), $thrown);
        foreach ($expected as $at => [$component, $class, $message]) {
            $error = $thrown[$at];
            self::assertSame($class, $error::class, "{$component} at {$at}");
            self::assertSame(0, $error->getCode());
            if (str_starts_with($message, '~')) {
                self::assertStringContainsString(substr($message, 1), $error->getMessage());
            } else {
                self::assertSame($message, $error->getMessage());
            }
        }
    }

    public function testPastTheListItAnswersFalse(): void
    {
        $unmet = self::UNMET;
        self::assertIsCallable($unmet);
        self::assertFalse($unmet(\count(self::thrown())));
        self::assertFalse($unmet(-1));
        $this->expectException(ArgumentCountError::class);
        $unmet();
    }

    /**
     * What the function throws at each place, until it answers.
     *
     * @return list<Throwable>
     */
    private static function thrown(): array
    {
        $unmet = self::UNMET;
        self::assertIsCallable($unmet);
        $thrown = [];
        for ($at = 0; ; ++$at) {
            try {
                self::assertFalse($unmet($at));

                return $thrown;
            } catch (Error $error) {
                $thrown[] = $error;
            }
        }
    }
}
