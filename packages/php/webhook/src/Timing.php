<?php

declare(strict_types=1);

namespace Lunarlight\Webhook;

/**
 * Which of a delivery's times is not accepted, beside {@see Reason::OutsideTolerance}, by the name
 * it has in every language.
 *
 * A scheme that signs a time is `Expired` or `IssuedAhead`; a token's times may each be refused for
 * one of their own, in the order they are asked: what it lacks or does not write as a time, then its
 * expiry, its `nbf`, its `iat`, and last how its times stand to each other.
 */
enum Timing: string
{
    /** Its time, or its expiry with the leeway, is past. */
    case Expired = 'expired';

    /** It is not valid yet: its `nbf` is ahead, past the leeway. */
    case NotYet = 'not_yet';

    /** It was signed or issued ahead of this clock, past the leeway. */
    case IssuedAhead = 'issued_ahead';

    /** It expires before it was issued. */
    case Backward = 'backward';

    /** It is valid for longer than the rules take, from its `iat` to its `exp`. */
    case TooLong = 'too_long';

    /** It says no time it expires. */
    case NoExpiry = 'no_expiry';

    /** It says no time it was issued, where one is asked for. */
    case NoIssue = 'no_issue';

    /** A time it says is not a whole number of seconds from 1970 to 2^53 - 1, the most every language reads exactly. */
    case NotWhole = 'not_whole';

    /** What the delivery is, after "it": the end of the sentence {@see Refused} says. */
    public function says(): string
    {
        return match ($this) {
            self::Expired => 'was signed too long ago, or has expired',
            self::NotYet => 'is not valid yet',
            self::IssuedAhead => 'was signed or issued ahead of this clock',
            self::Backward => 'expires before it was issued',
            self::TooLong => 'is valid for longer than is accepted',
            self::NoExpiry => 'says no time it expires',
            self::NoIssue => 'says no time it was issued',
            self::NotWhole => 'says a time that is not a whole number of seconds from 1970',
        };
    }
}
