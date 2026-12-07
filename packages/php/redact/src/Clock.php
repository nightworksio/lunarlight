<?php

declare(strict_types=1);

namespace Lunarlight\Redact;

use DateTimeImmutable;

/**
 * What tells {@see Learned} the time, so that it lets a value go once it can no longer be valid.
 * It asks as a PSR-20 clock is asked, so one class can be both.
 */
interface Clock
{
    public function now(): DateTimeImmutable;
}
