<?php

declare(strict_types=1);

namespace Lunarlight\Backoff;

use Lunarlight\Backoff\Internal\Waits;
use ValueError;

/**
 * What a request a breaker let through came to, as the breaker counts it. Which answers are which
 * is the caller's to say, who knows the service.
 */
final readonly class Outcome
{
    private function __construct(
        /** Which outcome it is. */
        public OutcomeKind $kind,
        /** What a failure was about, where it was about anything. */
        public ?Target $target,
        /** How long a rate limit asked to wait, in milliseconds, where it named a wait. */
        public ?int $after,
    ) {}

    /** The service answered, whatever it answered, short of a failure or a rate limit. */
    public static function answered(): self
    {
        return new self(OutcomeKind::Answered, null, null);
    }

    /** The service failed, about `target` where there was one. */
    public static function failed(?Target $target): self
    {
        return new self(OutcomeKind::Failed, $target, null);
    }

    /** The service failed, about the target `name` stands for. */
    public static function failedAbout(string $name): self
    {
        return self::failed(Target::of($name));
    }

    /**
     * The service refused it for its rate limit, naming a wait of `after` milliseconds where it did.
     *
     * @throws ValueError where `after` is below 0 or above {@see Backoff::MOST}
     */
    public static function throttled(?int $after): self
    {
        if ($after !== null) {
            Waits::check($after, 'the wait a rate limit names');
        }

        return new self(OutcomeKind::Throttled, null, $after);
    }

    /** The request was never sent, or was given up before it was answered. */
    public static function untold(): self
    {
        return new self(OutcomeKind::Untold, null, null);
    }
}
