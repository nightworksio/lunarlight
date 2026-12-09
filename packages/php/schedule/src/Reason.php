<?php

declare(strict_types=1);

namespace Lunarlight\Schedule;

/** Why a text is not a schedule or a quiet window, by the name it has in every language. */
enum Reason: string
{
    /** The text is longer than {@see Cron::MOST_BYTES}, which no schedule needs. */
    case TooLong = 'too_long';
    /** The expression has another number of fields than five. */
    case Fields = 'fields';
    /** The text starts with `@` and is not one of the four shortcuts. */
    case Shortcut = 'shortcut';
    /** A field names a month or a day by a word: only numbers are read. */
    case Name = 'name';
    /** A field holds `L`, `W`, `#` or `?`, which other dialects read and this one does not. */
    case Special = 'special';
    /** A part of a field is not a number, a range, `*` or one of those with a step. */
    case Value = 'value';
    /** A number is outside its field's bounds. */
    case OutOfBounds = 'out_of_bounds';
    /** A range starts after it ends: cron has never read one as wrapping around. */
    case Backwards = 'backwards';
    /** A step is zero, or larger than the field's most value. */
    case Step = 'step';
    /** The expression names only days its months never have, so it would never fire. */
    case Never = 'never';
    /** A quiet window is not two times of day joined by `-`. */
    case Window = 'window';
    /** A time of day has an hour past 23 or a minute past 59. */
    case Time = 'time';
    /** A quiet window starts and ends at the same minute, and would mute nothing. */
    case NoWidth = 'no_width';

    /** What it means, as a sentence without its full stop, naming the field it is about where there is one. */
    public function says(?Field $field): string
    {
        $name = $field->value ?? '';
        $low = $field?->low() ?? 0;
        $high = $field?->high() ?? 0;

        return match ($this) {
            self::TooLong => 'the text is longer than ' . Cron::MOST_BYTES . ' bytes',
            self::Fields => 'the expression does not have five fields',
            self::Shortcut => 'the shortcut is none of @hourly, @daily, @weekly and @monthly',
            self::Name => "the {$name} field names a word where it needs a number",
            self::Special => "the {$name} field holds L, W, # or ?, which this cron does not read",
            self::Value => "the {$name} field holds a part that is no number, range or step",
            self::OutOfBounds => "the {$name} field holds a number outside {$low} to {$high}",
            self::Backwards => "the {$name} field holds a range that starts after it ends",
            self::Step => "the {$name} field holds a step that is not 1 to {$high}",
            self::Never => 'the expression names only days its months never have',
            self::Window => 'the window is not two times of day joined by -',
            self::Time => 'the window holds an hour past 23 or a minute past 59',
            self::NoWidth => 'the window starts and ends at the same minute',
        };
    }
}
