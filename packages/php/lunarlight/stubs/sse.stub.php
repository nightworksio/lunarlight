<?php

// The classes ext-lunarlight registers for `sse`, as PHP declares them, for an analysis and for an
// editor, under `Lunarlight\Sse\`. A plain value is a `readonly` property, which the extension
// serves by a getter. It is never loaded: the extension defines these classes. The extension's
// `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Sse {
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use RuntimeException;
    use SensitiveParameter;
    use ValueError;

    /** Why a stream was not read on, or an event not written, by the name each has in every language. */
    enum Reason: string
    {
        /** A line of the stream is longer than the limit, its end not counted. */
        case LineTooLong = 'line_too_long';

        /** An event's data, its lines joined, is longer than the limit. */
        case EventTooLarge = 'event_too_large';

        /** The line being read and the event being gathered hold more than the limit between them. */
        case HeldTooMuch = 'held_too_much';

        /** An id holds a line break, which would end its line and start another field. */
        case IdBreaksLine = 'id_breaks_line';

        /** An id holds NUL, which a reader ignores the whole id for. */
        case IdHoldsNull = 'id_holds_null';

        /**
         * An id to resume from cannot be sent back in a `Last-Event-ID` header: it holds a control
         * character, a space or a tab at either end, or a character past ASCII.
         */
        case IdUnsendable = 'id_unsendable';

        /** An event name holds a line break, which would end its line and start another field. */
        case NameBreaksLine = 'name_breaks_line';

        /** A `retry` is longer than a reader takes. */
        case RetryTooLong = 'retry_too_long';
    }

    /**
     * Why a stream was not read on, or an event not written: the reason, and the limit a stream
     * passed. It holds nothing of the stream or the event, so it may be printed. Only the extension
     * makes one. Where the extension carries `problem`, it explains itself as the problem its reader
     * sees.
     */
    final class SseError extends RuntimeException implements Explain, Refusal
    {
        /** What is wrong. */
        public readonly Reason $reason;

        /**
         * The limit the stream passed, in bytes: for {@see Reason::LineTooLong},
         * {@see Reason::EventTooLarge} and {@see Reason::HeldTooMuch} alone.
         */
        public readonly ?int $limit;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): Reason
        {
        }

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        /**
         * This refusal, explained as the problem `code`: what happened, what it means and what to do,
         * with the refusal's message as its detail.
         */
        public function explain(Code $code): Problem
        {
        }

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
        {
        }
    }

    /**
     * What a parser holds at most, in bytes of the stream: the bytes of one line, its end not
     * counted, the bytes of one event's data, and the bytes it holds at once. A stream is written by
     * someone else and may never end, and past a limit it is refused and read no further.
     */
    final class Limits
    {
        /**
         * The parser's own limits: sixteen MiB in one line and in one event's data, and thirty-two
         * held at once.
         */
        public function __construct()
        {
        }

        /**
         * The same limits, with at most `line` bytes in one line, its end not counted.
         *
         * @throws ValueError where `line` is below 0
         */
        public function line(int $line): self
        {
        }

        /**
         * The same limits, with at most `event` bytes of data in one event, its lines joined with
         * `\n`.
         *
         * @throws ValueError where `event` is below 0
         */
        public function event(int $event): self
        {
        }

        /**
         * The same limits, holding at most `held` bytes at once: the line being read and the data and
         * name of the event being gathered.
         *
         * @throws ValueError where `held` is below 0
         */
        public function held(int $held): self
        {
        }

        /** The most bytes a line may have. */
        public function mostLine(): int
        {
        }

        /** The most bytes an event's data may have. */
        public function mostEvent(): int
        {
        }

        /** The most bytes held at once. */
        public function mostHeld(): int
        {
        }
    }

    /**
     * One event as the stream dispatched it: its name and the last event id when it was dispatched,
     * which it shows, and its data, which it does not, as a server may put a token in it. Only the
     * extension makes one.
     */
    final class Event
    {
        /** The event's name: what its last `event` field said, or `message` where none did. */
        public readonly string $name;

        /**
         * The last event id when it was dispatched, which an `id` field of this event or of any
         * before it set; null where none did, or the last set it to nothing.
         */
        public readonly ?string $id;

        private function __construct()
        {
        }

        /** The event's data: each of its `data` lines, joined with `\n`. */
        public function data(): string
        {
        }
    }

    /**
     * What a stream leaves for the connection after it: the last event id it dispatched that a
     * `Last-Event-ID` header can carry, and the reconnection time it asked for with `retry`. A stream
     * may set an id no header carries, and its events carry it; the reconnection keeps the last id
     * before it that the header can carry.
     */
    final class Reconnect
    {
        /** The header a reconnection sends the last event id in. */
        public const string HEADER = 'Last-Event-ID';

        /**
         * The longest `retry` taken, in milliseconds: 2⁵³ − 1, the largest integer every language
         * holds exactly. A longer one is ignored, as one that is not digits is.
         */
        public const int MOST_RETRY = 9_007_199_254_740_991;

        /**
         * The last event id the stream dispatched that a `Last-Event-ID` header can carry, or null
         * where it set none or set it to nothing.
         */
        public readonly ?string $lastEventId;

        /** The reconnection time the stream asked for, in milliseconds, or null where it asked none. */
        public readonly ?int $retry;

        /** No event id seen and no wait asked for: a first connection. */
        public function __construct()
        {
        }

        /**
         * Resuming from `id`, the last event id the caller kept, as from a store across a restart, with no wait asked
         * for.
         *
         * @throws SseError where the id holds a line break or NUL, or anything else a
         *                  `Last-Event-ID` header cannot carry
         */
        public static function resuming(#[SensitiveParameter] string $id): self
        {
        }

        /**
         * The same state, with the wait a stream asked for before, in milliseconds.
         *
         * @throws ValueError where it is below 0
         * @throws SseError where it is longer than {@see Reconnect::MOST_RETRY}
         */
        public function withRetry(int $milliseconds): self
        {
        }

        /**
         * The header a reconnection sends, its name and its value, or null where there is no id to
         * send.
         *
         * @return array{string, string}|null
         */
        public function header(): ?array
        {
        }

        /**
         * How long to wait before reconnecting, in milliseconds: what the stream asked for, or
         * `otherwise`, the caller's own, where it asked for nothing.
         *
         * @throws ValueError where `otherwise` is below 0
         */
        public function wait(int $otherwise): int
        {
        }
    }

    /**
     * Reads the bytes of one connection's stream, in whatever chunks they arrive, into events: any
     * split of the same bytes gives the same events, the same reconnection and the same refusal.
     * When the stream ends, an event that no blank line completed is dropped, as the standard says.
     */
    final class Parser
    {
        /**
         * A parser within `limits`, the parser's own where they are left out, for a first
         * connection, or for one that resumes from `reconnect`.
         */
        public function __construct(?Limits $limits = null, ?Reconnect $reconnect = null)
        {
        }

        /**
         * Reads `chunk`, the next bytes of the stream, and answers each event it completes, in order.
         *
         * @return list<Event>
         * @throws SseError where the stream passes one of the limits; the events the chunk completed
         *                  before that place are handed by {@see Parser::beforeRefusal()}, and each later call
         *                  throws the same refusal
         */
        public function feed(#[SensitiveParameter] string $chunk): array
        {
        }

        /**
         * The events the chunk last refused completed before the place it was refused, each handed
         * once, and none where no chunk was refused.
         *
         * @return list<Event>
         */
        public function beforeRefusal(): array
        {
        }

        /** What the next connection needs: the last event id dispatched and the wait asked for. */
        public function reconnect(): Reconnect
        {
        }

        /**
         * The stream has ended: an event that no blank line completed is dropped, and what the next
         * connection needs is handed back.
         */
        public function finish(): Reconnect
        {
        }
    }

    /**
     * One event, or a comment, as a server writes it into the stream. Data and comments are split
     * at each line break and written as several lines; an id or a name holding a line break is
     * refused, and so is an id holding NUL. A frame shows none of what it carries but by
     * {@see Frame::write()}.
     */
    final class Frame
    {
        /** A frame with nothing in it yet. */
        public function __construct()
        {
        }

        /** A frame carrying `data`, which a reader dispatches as a `message`. */
        public static function message(#[SensitiveParameter] string $data): self
        {
        }

        /** A frame of a comment alone, which every reader passes over. */
        public static function commentOnly(#[SensitiveParameter] string $comment): self
        {
        }

        /** The same frame, carrying `data`; data that is empty is still dispatched. */
        public function data(#[SensitiveParameter] string $data): self
        {
        }

        /** The same frame, with `comment` before its fields. */
        public function comment(#[SensitiveParameter] string $comment): self
        {
        }

        /**
         * The same frame, setting the last event id to `id`; an empty id sets it to nothing.
         *
         * @throws SseError where `id` holds a line break or NUL
         */
        public function id(#[SensitiveParameter] string $id): self
        {
        }

        /**
         * The same frame, naming its event `name`; an empty name is the default, `message`.
         *
         * @throws SseError where `name` holds a line break
         */
        public function name(string $name): self
        {
        }

        /**
         * The same frame, asking the client to wait `milliseconds` before it reconnects.
         *
         * @throws ValueError where it is below 0
         * @throws SseError where it is longer than {@see Reconnect::MOST_RETRY}
         */
        public function retry(int $milliseconds): self
        {
        }

        /** The frame as the stream carries it, ending with the blank line that dispatches it. */
        public function write(): string
        {
        }
    }
}
