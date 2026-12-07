<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

/**
 * What an inbox's answer to a delivery means: `delivered`, it took the activity; `gone`, the
 * inbox is gone for good, so its follower can be let go; `later`, it could not take the activity
 * now, so deliver it again later, after the wait it names where it names one; or `refused`, and
 * delivering it again changes nothing.
 */
final readonly class Outcome
{
    private function __construct(
        /** `delivered`, `gone`, `later` or `refused`. */
        public string $kind,
        /** The wait in seconds a `later` one names, where it names one. */
        public ?float $after = null,
        /** The status a `refused` one answered. */
        public ?int $status = null,
    ) {}

    /** @internal */
    public static function delivered(): self
    {
        return new self('delivered');
    }

    /** @internal */
    public static function gone(): self
    {
        return new self('gone');
    }

    /** @internal */
    public static function later(?float $after): self
    {
        return new self('later', $after);
    }

    /** @internal */
    public static function refused(int $status): self
    {
        return new self('refused', status: $status);
    }
}
