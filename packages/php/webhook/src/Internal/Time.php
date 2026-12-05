<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Internal;

/**
 * The signed time, and how far it may be from now.
 *
 * @internal
 */
final readonly class Time
{
    /** How many seconds it may differ, where the vendor documents no other number. */
    public const int FIVE_MINUTES = 300;

    public function __construct(
        /** The header it is in, or nothing where the signature's own holds it. */
        public ?string $header = null,
        /** In seconds, to either side. */
        public int $tolerance = self::FIVE_MINUTES,
        /** How many of what it counts are in a second. */
        public int $perSecond = 1,
    ) {}
}
