<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use DateTimeImmutable;
use Psr\Clock\ClockInterface;

/** A clock of PSR-20 that tells one instant, whenever it is asked. */
final readonly class Stopped implements ClockInterface
{
    public function __construct(private DateTimeImmutable $at)
    {
    }

    /** A clock stopped at the instant `$at` writes. */
    public static function at(string $at): self
    {
        return new self(new DateTimeImmutable($at));
    }

    public function now(): DateTimeImmutable
    {
        return $this->at;
    }
}
