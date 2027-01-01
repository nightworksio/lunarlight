<?php

// The classes ext-lunarlight registers for `backoff`, as PHP declares them, for an analysis and for
// an editor, under `Lunarlight\Backoff\`. A plain value is a `readonly` property, which the
// extension serves by a getter. It is never loaded: the extension defines these classes. The
// extension's `tests/StubTest.php` holds each class, property and method here to the extension's
// own.

declare(strict_types=1);

namespace Lunarlight\Backoff {
    use JsonSerializable;
    use Lunarlight\Clock\Clock;
    use Lunarlight\Problem\Refusal;
    use Psr\Clock\ClockInterface;
    use SensitiveParameter;
    use TypeError;
    use UnexpectedValueException;
    use ValueError;

    /**
     * How long to wait before trying again: {@see Backoff::$first} milliseconds after the first
     * failure, doubled after each failure in a row, up to {@see Backoff::$longest}.
     *
     * A success starts the waits from the first again, so a client that was served for an hour and
     * failed waits as little as one that never failed. One that keeps failing asks less and less
     * often.
     *
     * With {@see Backoff::$jitter}, each wait falls between half of it and all of it, so clients
     * that failed together do not all try again at once. Where it falls is worked out in whole
     * milliseconds from a draw of 16 bits, so every language waits alike for the same draw:
     *
     *     wait  = first × 2^failures, held to longest, in whole milliseconds
     *     half  = wait ÷ 2, rounded down
     *     moved = half + half × draw ÷ 65,536, rounded down
     *
     * Where no draw can be made, the wait is not moved. A wait of any time at all is at least a
     * millisecond, moved or not, so rounding never has a client try again at once: only a first
     * wait of no time does.
     */
    final class Backoff
    {
        /**
         * The longest wait, in milliseconds: 2^53 − 1, some 285,000 years, the most a TypeScript
         * number holds exactly, so that both languages work a wait out alike.
         */
        public const int MOST = 9_007_199_254_740_991;

        /** The most failures in a row a wait is asked for: what 32 bits hold, as in Rust. */
        public const int MOST_FAILURES = 0xFFFF_FFFF;

        /** The wait after the first failure, in milliseconds. */
        public readonly int $first;

        /** The longest wait, in milliseconds. One shorter than the first is taken as the first. */
        public readonly int $longest;

        /** Whether each wait falls between half of it and all of it. */
        public readonly bool $jitter;

        /**
         * Waits from `first` to `longest`, jittered only where `jitter` asks for it: one that names
         * no jitter is taken as it was worked out, in every language alike.
         *
         * @throws ValueError where `first` or `longest` is below 0 or above {@see Backoff::MOST}
         */
        public function __construct(int $first, int $longest, bool $jitter = false)
        {
        }

        /**
         * A second at first, a minute at most, jittered: a client that lost its connection is back
         * within a second, and a service that is down is asked once a minute by each client, spread
         * across the minute.
         */
        public static function standard(): self
        {
        }

        /**
         * The wait, in milliseconds, after `failures` failures in a row, less one: 0 for the first,
         * moved by `draw` as the rule above works it out.
         *
         * @throws ValueError where `failures` is below 0 or above {@see Backoff::MOST_FAILURES}, or
         *                    `draw` is not from 0 to 65,535
         */
        public function wait(int $failures, ?int $draw = null): int
        {
        }
    }

    /**
     * How far, as a share of it, a wait is moved at random, shorter or longer: a tenth moves a wait
     * of a second to anywhere from 900 to 1,100 milliseconds.
     *
     * Many clients that failed at the same moment, because the service they share went down, would
     * otherwise all ask again at the same moment. Moved apart at random, they reach the service
     * spread out as it comes back. It is for a wait the client chose: one the service named, in
     * `Retry-After` or anywhere else, is best waited as it is.
     *
     * The move is worked out in whole milliseconds from a draw of 16 bits, so every language moves
     * a wait alike for the same draw:
     *
     *     spread = wait × percent ÷ 100, rounded down
     *     moved  = wait − spread + (2 × spread × draw) ÷ 65,536, rounded down, held to Backoff::MOST
     */
    final class Jitter
    {
        /** The share of the wait it moves it by, in percent. */
        public readonly int $percent;

        private function __construct()
        {
        }

        /**
         * A tenth of the wait either way: enough to spread clients that failed together, and too
         * little to change how long a run waits in all.
         */
        public static function tenth(): self
        {
        }

        /**
         * `percent` of the wait either way, where that is from none to all of it: a wait is never
         * moved to below nothing. Null otherwise.
         */
        public static function percent(int $percent): ?self
        {
        }

        /**
         * `wait` milliseconds, moved as `draw` says, and held to {@see Backoff::MOST}.
         *
         * @throws ValueError where `wait` is below 0 or above {@see Backoff::MOST}, or `draw` is not
         *                    from 0 to 65,535
         */
        public function spread(int $wait, int $draw): int
        {
        }
    }

    /**
     * The share of a wait a draw is. The draw is the caller's: two random bytes read as a
     * big-endian number, so the rule needs no source of its own.
     */
    final class Draw
    {
        private function __construct()
        {
        }

        /**
         * The share of `whole` milliseconds that `draw` is of 65,536, rounded down: from nothing for
         * a draw of 0 to just short of all of it for one of 65,535.
         *
         * @throws ValueError where `whole` is below 0 or above {@see Backoff::MOST}, or `draw` is
         *                    not from 0 to 65,535
         */
        public static function share(int $whole, int $draw): int
        {
        }
    }

    /**
     * What a failure was about, such as the site a request asked a service about, kept as the
     * 32-bit FNV-1a hash of its UTF-8.
     *
     * One site that makes a service fail says something about that site, not about the service, so
     * a {@see Breaker} counts a failure about the target it counted last once. A breaker holds the
     * hash and not the text: it is the same size for every target, and a store that keeps the
     * breaker never holds a host, an address or anything else the caller named. The hash is the
     * same in every language:
     *
     *     hash = 2,166,136,261
     *     for each byte of the UTF-8: hash = (hash XOR byte) × 16,777,619, kept to 32 bits
     */
    final class Target
    {
        /** The most a hash is: what 32 bits hold. */
        public const int MOST = 0xFFFF_FFFF;

        /** Its hash. */
        public readonly int $hash;

        private function __construct()
        {
        }

        /** The target `name` stands for, read as UTF-8 with each piece that is none as U+FFFD. */
        public static function of(#[SensitiveParameter] string $name): self
        {
        }

        /**
         * The target whose hash is `hash`, as a breaker kept elsewhere holds it.
         *
         * @throws ValueError where `hash` is not from 0 to {@see Target::MOST}
         */
        public static function hashed(int $hash): self
        {
        }
    }

    /**
     * When a {@see Breaker} opens and how long it stays open: what a breaker is held to, written in
     * code, while the breaker itself is kept in a store.
     *
     * It opens after {@see Trip::$failures} failures in a row, each about a target other than the
     * one before, and pauses for the {@see Trip::$pause}'s waits: the first after it opens, doubled
     * each time it opens again without a success in between. Once a pause is over one request at a
     * time is let through as a trial, which holds the breaker for at most {@see Trip::$trial}
     * milliseconds.
     */
    final class Trip
    {
        /** How many failures in a row open the breaker. None is taken as one. */
        public readonly int $failures;

        /**
         * How long it stays open: the first wait after it opens, the next after it opens again, and
         * so on. Where it is jittered, each pause is moved by the draw the breaker is given.
         */
        public readonly Backoff $pause;

        /**
         * How long a trial holds a half-open breaker before another request may go as the trial, in
         * milliseconds. A trial whose answer never comes holds it no longer. None is taken as a
         * millisecond, so a trial always holds it for a while.
         */
        public readonly int $trial;

        /**
         * @throws ValueError where `failures` is not from 0 to {@see Backoff::MOST_FAILURES}, or
         *                    `trial` from 0 to {@see Backoff::MOST}
         */
        public function __construct(int $failures, Backoff $pause, int $trial)
        {
        }

        /**
         * Five failures in a row, a pause of half a minute doubling to half an hour, jittered, and a
         * minute for a trial.
         */
        public static function standard(): self
        {
        }

        /** The longest pause, in milliseconds: the pause's longest, or its first where that is longer. */
        public function longest(): int
        {
        }
    }

    /** Which way an {@see Admission} went, by the name it has in every language. */
    enum AdmissionKind: string
    {
        /** Let through: the breaker is closed. */
        case Closed = 'closed';

        /** Let through as the one trial of a half-open breaker. */
        case Trial = 'trial';

        /** Refused: the breaker is open, and its pause not over. */
        case Open = 'open';

        /** Refused: the breaker is half-open, and another request is its trial. */
        case Trying = 'trying';
    }

    /** What a request a breaker let through came to, by the name it has in every language. */
    enum OutcomeKind: string
    {
        /** The service answered, whatever it answered, short of a failure or a rate limit. */
        case Answered = 'answered';

        /** The service failed. */
        case Failed = 'failed';

        /** The service refused it for its rate limit. */
        case Throttled = 'throttled';

        /** The request was never sent, or was given up before it was answered. */
        case Untold = 'untold';
    }

    /**
     * Whether a breaker lets a request go, and until when it does not, with the breaker as it is
     * after it was asked: a trial it let through holds it. The admission is handed back to
     * {@see Breaker::settle()} with the request's outcome, which is how a late answer is told from
     * the trial's. Only the extension makes one.
     */
    final class Admission
    {
        /** Which way it went. */
        public readonly AdmissionKind $kind;

        /**
         * When a trial stops holding the breaker, where it let one through, and where it refused,
         * when to ask again: when the pause or the trial's hold ends, in milliseconds since 1970.
         * Null where the breaker is closed.
         */
        public readonly ?int $until;

        /** Whether the request may go. */
        public readonly bool $admitted;

        /** The breaker after it was asked, to be kept. */
        public readonly Breaker $breaker;

        private function __construct()
        {
        }
    }

    /**
     * What a request a breaker let through came to, as the breaker counts it. Which answers are
     * which is the caller's to say, who knows the service.
     */
    final class Outcome
    {
        /** Which outcome it is. */
        public readonly OutcomeKind $kind;

        /** What a failure was about, where it was about anything. */
        public readonly ?Target $target;

        /** How long a rate limit asked to wait, in milliseconds, where it named a wait. */
        public readonly ?int $after;

        private function __construct()
        {
        }

        /** The service answered, whatever it answered, short of a failure or a rate limit. */
        public static function answered(): self
        {
        }

        /** The service failed, about `target` where there was one. */
        public static function failed(?Target $target = null): self
        {
        }

        /** The service failed, about the target `name` stands for. */
        public static function failedAbout(#[SensitiveParameter] string $name): self
        {
        }

        /**
         * The service refused it for its rate limit, naming a wait of `after` milliseconds where it
         * did.
         *
         * @throws ValueError where `after` is below 0 or above {@see Backoff::MOST}
         */
        public static function throttled(?int $after = null): self
        {
        }

        /** The request was never sent, or was given up before it was answered. */
        public static function untold(): self
        {
        }
    }

    /**
     * Whether to ask a service that has been failing, and what its answers say of it: a circuit
     * breaker.
     *
     * A client that keeps asking a service that is down waits out a failure each time, and adds its
     * load to a service that is trying to come back. A breaker stops it: after
     * {@see Trip::$failures} failures in a row it opens, and refuses every request for a pause,
     * without asking. Once the pause is over it is half-open: it lets one request through as a
     * trial, and refuses the rest until that is answered. A trial that is answered closes it; one
     * that fails opens it for twice the pause, up to the longest.
     *
     * It holds numbers and nothing else, so it is kept wherever the caller keeps state, and it is
     * the same JSON in every language, `{ "failures", "trips", "open_until_ms", "trial_until_ms",
     * "target" }`, so a breaker one language wrote another reads. It is told the time by a clock,
     * the extension's own or one of PSR-20, and by PHP's own where none is given, and an instant
     * before 1970 is 1970. It never changes: {@see Breaker::admit()} and {@see Breaker::settle()}
     * answer the breaker as it is after them, and a breaker shared through a store is written back
     * only where the store still holds what was read.
     *
     * - Every answer that is not a failure or a rate limit closes it, a late one included.
     * - A failure about the {@see Target} the last counted failure was about is not counted again,
     *   and a trial that fails that way proves nothing: the next request is the trial.
     * - A refusal for a rate limit opens it at once, for as long as the service asked, held to the
     *   longest pause, or for the next pause where it named no wait. A wait it names of no time says
     *   to ask again at once, and leaves the breaker as it is, handing on the trial it was.
     * - A failure that comes in while it is open, from a request let through before it opened, is
     *   passed over. A late refusal for a rate limit extends the pause where the wait it names ends
     *   later, and says nothing more: requests that went together and are refused together open it
     *   once.
     * - A request that was never sent says nothing of the service, and gives back the trial it held.
     */
    final class Breaker implements JsonSerializable
    {
        /**
         * The latest instant a breaker holds, in milliseconds since 1970: 2^53 − 1, the most a
         * TypeScript number holds exactly, so that every language keeps the same breaker.
         */
        public const int MOST_INSTANT = Backoff::MOST;

        /** The most a count of a breaker is: what 32 bits hold. */
        public const int MOST_COUNT = 0xFFFF_FFFF;

        /** How many failures were counted in a row. */
        public readonly int $failures;

        /** How many times it opened in a row, with no success in between. */
        public readonly int $trips;

        /** When its pause ends, in milliseconds since 1970, where it opened. Past it, it is half-open. */
        public readonly ?int $openUntil;

        /** When the trial that holds it stops holding it, where one was let through. */
        public readonly ?int $trialUntil;

        /** What the last counted failure was about, where it was about anything. */
        public readonly ?Target $target;

        private function __construct()
        {
        }

        /** A breaker that has seen nothing: closed. */
        public static function closed(): self
        {
        }

        /**
         * The breaker a store kept as `kept`: the JSON object it was written as, decoded into an
         * array. The three members that may be null may also be left out.
         *
         * @throws UnreadableBreaker where it is not a breaker
         */
        public static function fromArray(#[SensitiveParameter] mixed $kept): self
        {
        }

        /**
         * The breaker as a store keeps it, to be written as a JSON object.
         *
         * @return array{failures: int, trips: int, open_until_ms: ?int, trial_until_ms: ?int, target: ?int}
         */
        public function toArray(): array
        {
        }

        /** @return array{failures: int, trips: int, open_until_ms: ?int, trial_until_ms: ?int, target: ?int} */
        public function jsonSerialize(): array
        {
        }

        /**
         * Whether a request may go at the time `clock` tells, as `trip` says, with the breaker after
         * it: where the request is the trial of a half-open breaker, the breaker held for it.
         *
         * @throws TypeError where `clock` answers no date, or a date outside the years the engine
         *                   reads
         */
        public function admit(Trip $trip, Clock|ClockInterface|null $clock = null): Admission
        {
        }

        /**
         * The breaker after the request `admission` let through came to `outcome`, at the time
         * `clock` tells, as `trip` says. `draw` moves the pause where it opens and the trip's pause
         * is jittered, as {@see Backoff::wait()} takes it. An admission that refused the request
         * changes nothing: that request was never sent.
         *
         * @throws ValueError where `draw` is not from 0 to 65,535
         * @throws TypeError as {@see Breaker::admit()} throws of `clock`
         */
        public function settle(
            Trip $trip,
            Admission $admission,
            Outcome $outcome,
            Clock|ClockInterface|null $clock = null,
            ?int $draw = null,
        ): self {
        }
    }

    /**
     * A kept breaker that is not one: not an object of its five members, or a number out of the
     * range a breaker holds. Its kind is `unreadable` in every language. Only the extension makes
     * one.
     */
    final class UnreadableBreaker extends UnexpectedValueException implements Refusal
    {
        private function __construct()
        {
        }

        /** The kind of the error, in `snake_case`: the name it has in every language. */
        public function kind(): string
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
     * How fast requests may go: {@see Rate::$burst} at once, and one more each {@see Rate::$every}
     * milliseconds.
     *
     * A bucket and not a fixed gap between requests, because a caller that has been quiet for a
     * while has used none of its share, and may spend a little of it at once without asking more
     * over time than one request each interval.
     */
    final class Rate
    {
        /** How long the bucket takes to gain one request back, in milliseconds. None paces nothing. */
        public readonly int $every;

        /**
         * How many requests the bucket holds when it is full. A burst of none is taken as one: a
         * bucket that holds nothing would let nothing through.
         */
        public readonly int $burst;

        /**
         * One request each `every` milliseconds, `burst` at once, one where it is left out.
         *
         * @throws ValueError where `every` is below 0 or above {@see Backoff::MOST}, or `burst` is
         *                    not from 0 to 4,294,967,295
         */
        public function __construct(int $every, int $burst = 1)
        {
        }

        /** No pace at all. */
        public static function unpaced(): self
        {
        }
    }

    /**
     * What taking from a {@see Bucket} came to, with the bucket after it: the bucket as it was where
     * the cost was not let through, or was only asked about. Only the extension makes one.
     */
    final class Taken
    {
        /** Whether the requests were let through. */
        public readonly bool $admitted;

        /** How many requests of a cost of one the bucket still holds after it. */
        public readonly int $remaining;

        /**
         * How long until the bucket holds as many as were asked, in milliseconds: none where they
         * were let through, and null where it never will, because they are more than it holds full.
         * A caller that refused a request says this in its `Retry-After`.
         */
        public readonly ?int $wait;

        /**
         * How long until the bucket is full again, in milliseconds, after what was let through: what
         * a caller says in its rate limit's reset.
         */
        public readonly int $fullIn;

        /** The bucket after it, to be kept. */
        public readonly Bucket $bucket;

        private function __construct()
        {
        }
    }

    /**
     * The turn a {@see Bucket} gave a request, with the bucket after it. Only the extension makes
     * one.
     */
    final class Turn
    {
        /** How long the request waits for its turn, in milliseconds: none where the bucket held it. */
        public readonly int $wait;

        /** The bucket after it, to be kept. */
        public readonly Bucket $bucket;

        private function __construct()
        {
        }
    }

    /**
     * A token bucket kept as one instant: when it is full again.
     *
     * A bucket that let a request through is full again {@see Rate::$every} later, and one that let
     * `n` through at once `n` of it later; a request is let through while that instant is no more
     * than the bucket's worth of intervals ahead of the time it comes. So the whole bucket is that
     * instant, in whole milliseconds since 1970, which needs no refilling and is the same JSON in
     * every language, `{ "full_at_ms" }`, so processes that keep their buckets in one store share
     * them.
     *
     * It is told the time by a clock, the extension's own or one of PSR-20, and by PHP's own where
     * none is given, and an instant before 1970 is 1970. It never changes: {@see Bucket::take()}
     * answers the bucket as it is after it, and a bucket shared through a store is written back
     * only where the store still holds what was read.
     */
    final class Bucket implements JsonSerializable
    {
        /** When it is full again, in milliseconds since 1970, where it is not full before then. */
        public readonly int $fullAt;

        private function __construct()
        {
        }

        /** A bucket that has let nothing through: full. */
        public static function full(): self
        {
        }

        /**
         * The bucket a store kept as `kept`: the JSON object it was written as, decoded into an
         * array.
         *
         * @throws UnreadableBucket where it is not a bucket
         */
        public static function fromArray(#[SensitiveParameter] mixed $kept): self
        {
        }

        /**
         * The bucket as a store keeps it, to be written as a JSON object.
         *
         * @return array{full_at_ms: int}
         */
        public function toArray(): array
        {
        }

        /** @return array{full_at_ms: int} */
        public function jsonSerialize(): array
        {
        }

        /**
         * Takes `cost` requests from it at the time `clock` tells, as `rate` says, where it holds
         * them, with the bucket after it: as it was where it does not. A cost of more than it holds
         * full never goes; a rate that paces nothing lets everything through and changes nothing.
         *
         * @throws ValueError where `cost` is not from 0 to 4,294,967,295
         * @throws TypeError where `clock` answers no date, or a date outside the years the engine
         *                   reads
         */
        public function take(Rate $rate, Clock|ClockInterface|null $clock = null, int $cost = 1): Taken
        {
        }

        /**
         * What {@see Bucket::take()} would answer, with the bucket as it is.
         *
         * @throws ValueError as {@see Bucket::take()} throws
         * @throws TypeError as {@see Bucket::take()} throws
         */
        public function peek(Rate $rate, Clock|ClockInterface|null $clock = null, int $cost = 1): Taken
        {
        }

        /**
         * Takes the next turn from it at the time `clock` tells, as `rate` says, whether it holds a
         * request or not, with the bucket after it. It never refuses: the turn waits until the
         * bucket holds it, none where it does, so a sender that sends every request it is handed,
         * each at its turn, takes them this way. A rate that paces nothing waits none and changes
         * nothing.
         *
         * @throws TypeError where `clock` answers no date, or a date outside the years the engine
         *                   reads
         */
        public function turn(Rate $rate, Clock|ClockInterface|null $clock = null): Turn
        {
        }

        /**
         * The bucket with `cost` requests given back, as `rate` counts them: requests it let through
         * that were never served, because a limit after it refused them. Never fuller than full.
         *
         * @throws ValueError where `cost` is not from 0 to 4,294,967,295
         */
        public function giveBack(Rate $rate, int $cost): self
        {
        }
    }

    /**
     * A kept bucket that is not one: not an object of its one member, or an instant out of the
     * range a bucket holds. Its kind is `unreadable` in every language. Only the extension makes
     * one.
     */
    final class UnreadableBucket extends UnexpectedValueException implements Refusal
    {
        private function __construct()
        {
        }

        /** The kind of the error, in `snake_case`: the name it has in every language. */
        public function kind(): string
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
}
