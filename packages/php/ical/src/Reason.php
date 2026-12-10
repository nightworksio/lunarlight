<?php

declare(strict_types=1);

namespace Lunarlight\Ical;

/** Why a calendar is not read or not written, by the name it has in every language. */
enum Reason: string
{
    /** The file has more bytes than are read. */
    case TooLarge = 'too_large';
    /** A line, once its folds are joined, is longer than is read. */
    case LineTooLong = 'line_too_long';
    /** The file has more components than are read. */
    case TooManyComponents = 'too_many_components';
    /** The file has more properties than are read. */
    case TooManyProperties = 'too_many_properties';
    /** The file has more parameter values than are read. */
    case TooManyParams = 'too_many_params';
    /** Components nest deeper than is read. */
    case TooDeep = 'too_deep';
    /** A line is not UTF-8, once its folds are joined. */
    case NotText = 'not_text';
    /**
     * A line is not a content line: no name, no `:` after the name and the parameters, a parameter
     * with no `=`, a quote left open, or a control character but the tab.
     */
    case Syntax = 'syntax';
    /** A component is not ended before the file is. */
    case Unclosed = 'unclosed';
    /** An `END` ends no component, or another one than the last begun. */
    case Mismatched = 'mismatched';
    /** A property stands outside every component. */
    case Outside = 'outside';
    /** The file holds no calendar at all. */
    case Empty = 'empty';
    /** A component outside every other is not a `VCALENDAR`. */
    case NotCalendar = 'not_calendar';
    /** The file holds more than the one calendar asked for. */
    case Several = 'several';
    /** A value an event is placed by cannot be read as its type, or is given twice. */
    case Value = 'value';
    /**
     * An event has both a `DTEND` and a `DURATION`, which RFC 5545 forbids, so there is no telling
     * which one it ends by.
     */
    case EndAndDuration = 'end_and_duration';
    /** A time to be written is outside the years 0 to 9999, which four digits write. */
    case Year = 'year';
    /** A name to be written is not letters, digits and `-`. */
    case Name = 'name';
    /** A value to be written as it is holds a control character, which would end its line early. */
    case Control = 'control';

    /** What the reason says, without where or how much, as the Rust crate says it. */
    public function says(): string
    {
        return match ($this) {
            self::TooLarge => 'the file is larger than is read',
            self::LineTooLong => 'a line is longer than is read',
            self::TooManyComponents => 'the file has more components than are read',
            self::TooManyProperties => 'the file has more properties than are read',
            self::TooManyParams => 'the file has more parameter values than are read',
            self::TooDeep => 'components nest deeper than is read',
            self::NotText => 'a line is not UTF-8',
            self::Syntax => 'a line is not a content line',
            self::Unclosed => 'a component is not ended',
            self::Mismatched => 'an END ends no component begun',
            self::Outside => 'a property is outside every component',
            self::Empty => 'the file holds no calendar',
            self::NotCalendar => 'a component outside every other is not a VCALENDAR',
            self::Several => 'the file holds more than one calendar',
            self::Value => 'a value cannot be read or written as its type',
            self::EndAndDuration => 'an event has both an end and a duration',
            self::Year => 'a time is outside the years 0 to 9999',
            self::Name => 'a name is not letters, digits and -',
            self::Control => 'a value holds a control character',
        };
    }
}
