<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use DateTimeImmutable;
use Psr\Clock\ClockInterface;

/** A clock of PSR-20 that tells one instant until a test moves it to another. */
final class Moving implements ClockInterface
{
    public function __construct(private DateTimeImmutable $at)
    {
    }

    /** A clock at the instant `$at` writes. */
    public static function at(string $at): self
    {
        return new self(new DateTimeImmutable($at));
    }

    public function now(): DateTimeImmutable
    {
        return $this->at;
    }

    /** Tells the instant `$at` writes from now on. */
    public function move(string $at): void
    {
        $this->at = new DateTimeImmutable($at);
    }

    /** Tells an instant past the year 9999 from now on, which no engine reads. */
    public function movePast(): void
    {
        $this->at = $this->at->setTimestamp(1_000_000_000_000);
    }
}
