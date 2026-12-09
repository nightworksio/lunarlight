<?php

declare(strict_types=1);

namespace Lunarlight\Schedule;

/** A field of a cron expression, by where it stands, under the name it has in every language. */
enum Field: string
{
    /** The first field: the minute, 0 to 59. */
    case Minute = 'minute';
    /** The second field: the hour, 0 to 23. */
    case Hour = 'hour';
    /** The third field: the day of the month, 1 to 31. */
    case Day = 'day';
    /** The fourth field: the month, 1 to 12. */
    case Month = 'month';
    /** The fifth field: the day of the week, 0 to 7, Sunday both first and last. */
    case Weekday = 'weekday';

    /** The least value the field takes. */
    public function low(): int
    {
        return match ($this) {
            self::Day, self::Month => 1,
            default => 0,
        };
    }

    /** The most value the field takes. */
    public function high(): int
    {
        return match ($this) {
            self::Minute => 59,
            self::Hour => 23,
            self::Day => 31,
            self::Month => 12,
            self::Weekday => 7,
        };
    }
}
