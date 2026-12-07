<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Tests;

use DateTimeImmutable;
use Lunarlight\Redact\Clock;

/** A clock that says what it was last told. */
final class StoppedClock implements Clock
{
    public function __construct(private DateTimeImmutable $at) {}

    public function now(): DateTimeImmutable
    {
        return $this->at;
    }

    /** It says `at` from now on. */
    public function set(DateTimeImmutable $at): void
    {
        $this->at = $at;
    }
}
