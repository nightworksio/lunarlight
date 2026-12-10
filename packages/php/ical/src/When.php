<?php

declare(strict_types=1);

namespace Lunarlight\Ical;

use DateTimeImmutable;
use DateTimeZone;
use InvalidArgumentException;
use SensitiveParameter;

/**
 * When something starts or ends, in one of the four forms RFC 5545 writes.
 *
 * A moment that happened once everywhere is {@see Form::Utc}. A wall-clock time is
 * {@see Form::Zoned} where its zone is named, as a meeting at nine in Amsterdam stays at nine when
 * the clocks change, and {@see Form::Floating} where it is in whatever zone it is read, as a
 * reminder to take a pill at eight is. A day is {@see Form::Date}, and is the same day in every
 * zone. A time is to the second, in the years -9999 to 9999 the Rust crate's `jiff` holds, and only
 * the years 0 to 9999 are written.
 */
final readonly class When
{
    /** @throws InvalidArgumentException where the parts name no time */
    private function __construct(
        /** Which of the four forms it is. */
        public Form $form,
        public int $year,
        public int $month,
        public int $day,
        public int $hour = 0,
        public int $minute = 0,
        public int $second = 0,
        /** The zone's name, as the `TZID` parameter writes it, for a zoned time. */
        #[SensitiveParameter]
        public ?string $zone = null,
    ) {
        $date = new DateTimeImmutable('@0')->setDate($year, $month, $day);
        $named = (int) $date->format('Y') === $year && (int) $date->format('n') === $month
            && (int) $date->format('j') === $day;
        if (!$named || abs($year) > 9999 || $hour < 0 || $hour > 23 || $minute < 0 || $minute > 59
            || $second < 0 || $second > 59 || $zone === '') {
            throw new InvalidArgumentException('the parts name no time');
        }
    }

    /**
     * A whole day.
     *
     * @throws InvalidArgumentException where there is no such day
     */
    public static function date(int $year, int $month, int $day): self
    {
        return new self(Form::Date, $year, $month, $day);
    }

    /**
     * A wall-clock time in whatever zone it is read.
     *
     * @throws InvalidArgumentException where there is no such time
     */
    public static function floating(int $year, int $month, int $day, int $hour, int $minute, int $second): self
    {
        return new self(Form::Floating, $year, $month, $day, $hour, $minute, $second);
    }

    /**
     * The moment `moment` is, to the second it is in.
     *
     * @throws InvalidArgumentException where it is outside the years -9999 to 9999
     */
    public static function utc(DateTimeImmutable $moment): self
    {
        $utc = $moment->setTimezone(new DateTimeZone('UTC'));
        $parts = array_map(intval(...), explode(' ', $utc->format('Y n j G i s')));
        [$year, $month, $day, $hour, $minute, $second] = $parts;

        return new self(Form::Utc, $year, $month, $day, $hour, $minute, $second);
    }

    /**
     * A wall-clock time in the zone `zone` names.
     *
     * @throws InvalidArgumentException where there is no such time, or the zone has no name
     */
    public static function zoned(
        int $year,
        int $month,
        int $day,
        int $hour,
        int $minute,
        int $second,
        #[SensitiveParameter]
        string $zone,
    ): self {
        return new self(Form::Zoned, $year, $month, $day, $hour, $minute, $second, $zone);
    }

    /** The moment it is, for a time in UTC; `null` for the other forms, which are no moment alone. */
    public function moment(): ?DateTimeImmutable
    {
        if ($this->form !== Form::Utc) {
            return null;
        }

        return new DateTimeImmutable('@0')->setDate($this->year, $this->month, $this->day)
            ->setTime($this->hour, $this->minute, $this->second);
    }
}
