<?php

declare(strict_types=1);

namespace Lunarlight\Tools;

use Override;
use SebastianBergmann\Comparator\Comparator;
use SebastianBergmann\Comparator\ComparisonFailure;
use SensitiveParameterValue;

/**
 * Compares two `SensitiveParameterValue`s by what they hold, so that `assertEquals` over objects
 * that keep a caller's data in one compares that data.
 *
 * PHPUnit compares an object by its properties, as a cast to an array reads them, and a
 * `SensitiveParameterValue` shows none: two of them are equal to it whatever they hold, and so is
 * every pair of objects that differ only in what such a value holds. The bootstrap registers this
 * comparator once, for every package's tests.
 *
 * A failure names neither value: what a test holds out of every dump's reach stays out of its
 * failure message, its diff among it.
 */
final class HeldComparator extends Comparator
{
    #[Override]
    public function accepts(mixed $expected, mixed $actual): bool
    {
        return $expected instanceof SensitiveParameterValue && $actual instanceof SensitiveParameterValue;
    }

    /** @throws ComparisonFailure where the two hold values that are not equal, naming neither */
    #[Override]
    public function assertEquals(
        mixed $expected,
        mixed $actual,
        float $delta = 0.0,
        bool $canonicalize = false,
        bool $ignoreCase = false,
    ): void {
        /** @var array{SensitiveParameterValue, SensitiveParameterValue} $pair as accepts() took them */
        $pair = [$expected, $actual];
        $held = [$pair[0]->getValue(), $pair[1]->getValue()];
        try {
            $this->factory()
                ->getComparatorFor($held[0], $held[1])
                ->assertEquals($held[0], $held[1], $delta, $canonicalize, $ignoreCase);
        } catch (ComparisonFailure) {
            throw new ComparisonFailure(
                $expected,
                $actual,
                '',
                '',
                'Failed asserting that two values held out of every dump\'s reach are equal: neither is shown.',
            );
        }
    }
}
