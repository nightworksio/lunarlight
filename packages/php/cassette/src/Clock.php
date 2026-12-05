<?php

declare(strict_types=1);

namespace Lunarlight\Cassette;

use DateTimeImmutable;

/**
 * What tells the recorder the time. It asks as a PSR-20 clock is asked, so one class can be both.
 */
interface Clock
{
    public function now(): DateTimeImmutable;
}
