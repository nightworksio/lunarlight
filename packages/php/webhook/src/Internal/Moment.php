<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Internal;

use DateTimeImmutable;
use DateTimeInterface;
use Lunarlight\Webhook\Reason;
use Lunarlight\Webhook\Refused;

/**
 * When a delivery says it was signed.
 *
 * @internal
 */
final readonly class Moment
{
    /** What it counts in: microseconds, the smallest part of a second PHP's clock has. */
    public const int SECOND = 1_000_000;

    public function __construct(private int $at, private int $tolerance) {}

    /**
     * Until when it is accepted.
     *
     * @throws Refused where that is not `now`
     */
    public function until(DateTimeInterface $now): DateTimeImmutable
    {
        $now = DateTimeImmutable::createFromInterface($now);
        if (abs($now->getTimestamp() * self::SECOND + $now->getMicrosecond() - $this->at) > $this->tolerance) {
            throw new Refused(Reason::OutsideTolerance);
        }

        return DateTimeImmutable::createFromTimestamp(($this->at + $this->tolerance) / self::SECOND);
    }
}
