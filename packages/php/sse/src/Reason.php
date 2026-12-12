<?php

declare(strict_types=1);

namespace Lunarlight\Sse;

/** Why a stream was not read on, or an event not written, by the name it has in every language. */
enum Reason: string
{
    /** A line of the stream is longer than its limit, its end not counted. */
    case LineTooLong = 'line_too_long';
    /** An event's data, its lines joined, is longer than its limit. */
    case EventTooLarge = 'event_too_large';
    /** The line being read and the event being gathered hold more than their limit between them. */
    case HeldTooMuch = 'held_too_much';
    /** An id to be written holds a line break, which would end its line and start another field. */
    case IdBreaksLine = 'id_breaks_line';
    /** An id to be written holds NUL, which a reader ignores the whole id for. */
    case IdHoldsNull = 'id_holds_null';
    /**
     * An id to resume from cannot be sent back in a `Last-Event-ID` header, as http's rule of a
     * header's value says: a control character, a space or a tab at either end, or a byte past ASCII.
     */
    case IdUnsendable = 'id_unsendable';
    /** An event name to be written holds a line break, which would start another field. */
    case NameBreaksLine = 'name_breaks_line';
    /** A `retry` to be written is longer than {@see Reconnect::MOST_RETRY}, which a reader ignores. */
    case RetryTooLong = 'retry_too_long';

    /** What it means, as a sentence without its full stop, with the limit it went past where it has one. */
    public function says(int $limit): string
    {
        return match ($this) {
            self::LineTooLong => "the stream has a line longer than {$limit} bytes",
            self::EventTooLarge => "the stream has an event larger than {$limit} bytes",
            self::HeldTooMuch => "the stream asks to hold more than {$limit} bytes",
            self::IdBreaksLine => 'the id holds a line break',
            self::IdHoldsNull => 'the id holds NUL',
            self::IdUnsendable => 'the id cannot be sent back in a header',
            self::NameBreaksLine => 'the event name holds a line break',
            self::RetryTooLong => 'the retry is longer than a reader takes',
        };
    }
}
