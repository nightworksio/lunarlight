<?php

declare(strict_types=1);

namespace Lunarlight\Ical\Internal;

use DateTimeImmutable;
use InvalidArgumentException;
use Lunarlight\Ical\Form;
use Lunarlight\Ical\Property;
use Lunarlight\Ical\When;
use SensitiveParameter;

/**
 * A time read from a property and written into one, in the four forms RFC 5545 writes.
 *
 * @internal
 */
final class Times
{
    /** A day, eight digits. */
    private const string DATE = '/^(\d{4})(\d{2})(\d{2})$/D';

    /** A wall-clock time to the second, its `T` and its `Z` in either case. */
    private const string DATE_TIME = '/^(\d{4})(\d{2})(\d{2})[Tt](\d{2})(\d{2})(\d{2})([Zz]?)$/D';

    /**
     * The time `property` holds, or `null` where it is not one of the four forms: a `VALUE` other
     * than `DATE` or `DATE-TIME`, a day that does not exist, a second past 59, or a `TZID` with no
     * name.
     *
     * Two things writers do that RFC 5545 does not ask are read as they mean: a day written without
     * `VALUE=DATE` is a day, and a `TZID` on a time in UTC is passed over, as the `Z` already says
     * which moment it is.
     */
    public static function read(Property $property): ?When
    {
        $kind = $property->findParam('VALUE')?->value();
        $value = $property->value();
        $dateOnly = match (true) {
            $kind === null => \strlen($value) === 8,
            strcasecmp($kind, 'DATE') === 0 => true,
            strcasecmp($kind, 'DATE-TIME') === 0 => false,
            default => null,
        };
        try {
            return match ($dateOnly) {
                null => null,
                true => self::day($value),
                false => self::wall($value, $property->findParam('TZID')?->value()),
            };
        } catch (InvalidArgumentException) {
            return null;
        }
    }

    /**
     * The day eight digits write.
     *
     * @throws InvalidArgumentException where there is no such day
     */
    private static function day(#[SensitiveParameter] string $value): ?When
    {
        return preg_match(self::DATE, $value, $part) === 1
            ? When::date((int) $part[1], (int) $part[2], (int) $part[3])
            : null;
    }

    /**
     * The wall-clock time or the moment a DATE-TIME writes, in the zone `zone` names where it has
     * one.
     *
     * @throws InvalidArgumentException where there is no such time, or the zone has no name
     */
    private static function wall(#[SensitiveParameter] string $value, #[SensitiveParameter] ?string $zone): ?When
    {
        if (preg_match(self::DATE_TIME, $value, $part) !== 1) {
            return null;
        }
        [$year, $month, $day, $hour, $minute, $second] = array_map(intval(...), \array_slice($part, 1, 6));
        $wall = When::floating($year, $month, $day, $hour, $minute, $second);
        if ($part[7] !== '') {
            $moment = new DateTimeImmutable('@0')->setDate($year, $month, $day)->setTime($hour, $minute, $second);

            return When::utc($moment);
        }

        return $zone === null ? $wall : When::zoned($year, $month, $day, $hour, $minute, $second, $zone);
    }

    /**
     * The property `name` that holds `when`, or `null` where it is outside the years 0 to 9999, which
     * four digits write.
     */
    public static function property(When $when, string $name): ?Property
    {
        if ($when->year < 0) {
            return null;
        }
        $date = \sprintf('%04d%02d%02d', $when->year, $when->month, $when->day);
        $time = \sprintf('%sT%02d%02d%02d', $date, $when->hour, $when->minute, $when->second);

        return match ($when->form) {
            Form::Date => Property::raw($name, $date)->withParam('VALUE', ['DATE']),
            Form::Floating => Property::raw($name, $time),
            Form::Utc => Property::raw($name, "{$time}Z"),
            Form::Zoned => Property::raw($name, $time)->withParam('TZID', [(string) $when->zone]),
        };
    }

    /** `moment` written in UTC to the second it is in, or `null` outside the years 0 to 9999. */
    public static function utc(DateTimeImmutable $moment): ?string
    {
        try {
            return self::property(When::utc($moment), 'DTSTAMP')?->value();
        } catch (InvalidArgumentException) {
            return null;
        }
    }
}
