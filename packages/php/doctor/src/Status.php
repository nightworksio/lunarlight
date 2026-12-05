<?php

declare(strict_types=1);

namespace Lunarlight\Doctor;

/**
 * How a check came out, in the four words every renderer and every other language's
 * implementation spells the same way.
 *
 * There are four because a reader decides one of four things: nothing to do, something worth
 * doing, something that must be done, or nothing is known. The cases are in the order a reader
 * says them, which is not the order of how bad they are: that is {@see Status::worst()}.
 */
enum Status: string
{
    /** What was checked holds. */
    case Ok = 'ok';

    /** It holds, at a cost or a risk worth knowing. Nothing is broken yet. */
    case Warn = 'warn';

    /** It does not hold, and something will not work until it is repaired. */
    case Fail = 'fail';

    /** It was not checked, so nothing is known either way. */
    case Skip = 'skip';

    /** Every status, the least bad first. */
    private const array RANKED = [self::Skip, self::Ok, self::Warn, self::Fail];

    /** @return list<self> every status, in the order a summary counts them */
    public static function all(): array
    {
        return [self::Fail, self::Warn, self::Ok, self::Skip];
    }

    /**
     * The worse of two statuses, which is how a report's own status is made from its checks'.
     *
     * A failure outranks a warning, and a warning outranks a check that holds. A skipped check
     * ranks below one that holds: it found nothing wrong, and it also found nothing.
     */
    public function worst(self $other): self
    {
        return self::RANKED[max(array_search($this, self::RANKED, true), array_search($other, self::RANKED, true))];
    }
}
