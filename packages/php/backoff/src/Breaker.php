<?php

declare(strict_types=1);

namespace Lunarlight\Backoff;

use JsonSerializable;
use Lunarlight\Backoff\Internal\Waits;
use Lunarlight\Bytes\Utf8;
use SensitiveParameter;
use ValueError;

/**
 * Whether to ask a service that has been failing, and what its answers say of it: a circuit breaker.
 *
 * A client that keeps asking a service that is down waits out a failure each time, and adds its load
 * to a service that is trying to come back. A breaker stops it: after {@see Trip::$failures}
 * failures in a row it opens, and refuses every request for a pause, without asking. Once the pause
 * is over it is half-open: it lets one request through as a trial, and refuses the rest until that
 * is answered. A trial that is answered closes it; one that fails opens it for twice the pause, up
 * to the longest.
 *
 * It holds numbers and nothing else, so it is kept wherever the caller keeps state, and it is the
 * same JSON in every language, `{ "failures", "trips", "open_until_ms", "trial_until_ms", "target" }`,
 * so a breaker one language wrote another reads. It reads no clock: each call is handed the time,
 * in milliseconds since 1970, held to 0 and {@see Breaker::MOST_INSTANT}. It never changes:
 * {@see Breaker::admit()} and {@see Breaker::settle()} answer the breaker as it is after them, and a
 * breaker shared through a store is written back only where the store still holds what was read.
 *
 * - Every answer that is not a failure or a rate limit closes it, a late one included.
 * - A failure about the {@see Target} the last counted failure was about is not counted again, and
 *   a trial that fails that way proves nothing: the next request is the trial.
 * - A refusal for a rate limit opens it at once, for as long as the service asked, held to the
 *   longest pause, or for the next pause where it named no wait.
 * - A failure that comes in while it is open, from a request let through before it opened, is passed
 *   over; a late refusal for a rate limit still extends the pause.
 * - A request that was never sent says nothing of the service, and gives back the trial it held.
 */
final readonly class Breaker implements JsonSerializable
{
    /**
     * The latest instant a breaker holds, in milliseconds since 1970: 2^53 − 1, some 285,000 years,
     * the most a TypeScript number holds exactly, so that every language keeps the same breaker.
     */
    public const int MOST_INSTANT = Backoff::MOST;

    /** The most a count of a breaker is: what 32 bits hold. */
    public const int MOST_COUNT = 0xFFFF_FFFF;

    /** The most characters of a kept text a refusal quotes. */
    private const int SHOWN = 32;

    private function __construct(
        private int $failures,
        private int $trips,
        private ?int $openUntil,
        private ?int $trialUntil,
        private ?Target $target,
    ) {}

    /** A breaker that has seen nothing: closed. */
    public static function closed(): self
    {
        return new self(0, 0, null, null, null);
    }

    /**
     * The breaker a store kept as `kept`: the JSON object it was written as, decoded into an array.
     * The three keys that may be null may also be left out.
     *
     * @throws UnreadableBreaker where it is not a breaker
     */
    public static function fromArray(#[SensitiveParameter] mixed $kept): self
    {
        if (!\is_array($kept) || array_is_list($kept) && $kept !== []) {
            throw new UnreadableBreaker('a kept breaker is an object');
        }
        $unknown = array_diff(array_keys($kept), ['failures', 'trips', 'open_until_ms', 'trial_until_ms', 'target']);
        if ($unknown !== []) {
            throw new UnreadableBreaker('a kept breaker holds no ' . implode(', ', $unknown));
        }
        $target = self::number($kept, 'target', Target::MOST);

        return new self(
            self::count($kept, 'failures'),
            self::count($kept, 'trips'),
            self::number($kept, 'open_until_ms', self::MOST_INSTANT),
            self::number($kept, 'trial_until_ms', self::MOST_INSTANT),
            $target === null ? null : Target::hashed($target),
        );
    }

    /**
     * The breaker as a store keeps it, to be written as a JSON object.
     *
     * @return array{failures: int, trips: int, open_until_ms: ?int, trial_until_ms: ?int, target: ?int}
     */
    public function toArray(): array
    {
        return [
            'failures' => $this->failures,
            'trips' => $this->trips,
            'open_until_ms' => $this->openUntil,
            'trial_until_ms' => $this->trialUntil,
            'target' => $this->target?->get(),
        ];
    }

    /** @return array{failures: int, trips: int, open_until_ms: ?int, trial_until_ms: ?int, target: ?int} */
    public function jsonSerialize(): array
    {
        return $this->toArray();
    }

    /**
     * Whether a request may go at `now`, as `trip` says, with the breaker after it: where the request
     * is the trial of a half-open breaker, the breaker held for it.
     */
    public function admit(Trip $trip, int $now): Admission
    {
        $now = self::instant($now);
        if ($this->openUntil === null) {
            return new Admission(AdmissionKind::Closed, null, $this);
        }
        if ($now < $this->openUntil) {
            return new Admission(AdmissionKind::Open, $this->openUntil, $this);
        }
        if ($this->trialUntil !== null && $now < $this->trialUntil) {
            return new Admission(AdmissionKind::Trying, $this->trialUntil, $this);
        }
        $until = min($now + max($trip->trial, 1), self::MOST_INSTANT);

        return new Admission(
            AdmissionKind::Trial,
            $until,
            new self($this->failures, $this->trips, $this->openUntil, $until, $this->target),
        );
    }

    /**
     * The breaker after the request `admission` let through came to `outcome` at `now`, as `trip`
     * says. `draw` moves the pause where it opens and the trip's pause is jittered, as
     * {@see Backoff::wait()} takes it. An admission that refused the request changes nothing: that
     * request was never sent.
     *
     * @throws ValueError where `draw` is not from 0 to 65,535
     */
    public function settle(Trip $trip, Admission $admission, Outcome $outcome, int $now, ?int $draw): self
    {
        if ($draw !== null) {
            Waits::draw($draw);
        }
        if (!$admission->admitted()) {
            return $this;
        }
        $now = self::instant($now);
        // The trial that holds it, whose hold was not taken over: each holds it until a later instant.
        $trial = $admission->kind === AdmissionKind::Trial && $this->trialUntil === $admission->until;

        return match ($outcome->kind) {
            OutcomeKind::Answered => self::closed(),
            OutcomeKind::Untold => $this->givenBack($trial),
            OutcomeKind::Throttled => $this->opened(
                $now,
                $outcome->after === null
                    ? $trip->pause->wait($this->trips, $draw)
                    : min($outcome->after, $trip->longest()),
                $trial,
                $this->failures,
                $this->target,
            ),
            OutcomeKind::Failed => $this->failed($trip, $outcome->target, $trial, $now, $draw),
        };
    }

    /** How many failures were counted in a row. */
    public function failures(): int
    {
        return $this->failures;
    }

    /** How many times it opened in a row, with no success in between. */
    public function trips(): int
    {
        return $this->trips;
    }

    /** When its pause ends, in milliseconds since 1970, where it opened. Past it, it is half-open. */
    public function openUntil(): ?int
    {
        return $this->openUntil;
    }

    /** When the trial that holds it stops holding it, where one was let through. */
    public function trialUntil(): ?int
    {
        return $this->trialUntil;
    }

    /** What the last counted failure was about, where it was about anything. */
    public function target(): ?Target
    {
        return $this->target;
    }

    /** After a failure about `target`, which the trial came to where `trial` says so. */
    private function failed(Trip $trip, ?Target $target, bool $trial, int $now, ?int $draw): self
    {
        // A breaker that is open acts on what a late failure says already.
        if ($this->openUntil !== null && !$trial) {
            return $this;
        }
        if ($target !== null && $target->get() === $this->target?->get()) {
            return $this->givenBack($trial);
        }
        // There is one failure at least, so a trip of none opens on it as a trip of one does.
        $failures = min($this->failures + 1, self::MOST_COUNT);
        if (!$trial && $failures < $trip->failures) {
            return new self($failures, $this->trips, $this->openUntil, $this->trialUntil, $target);
        }

        return $this->opened($now, $trip->pause->wait($this->trips, $draw), $trial, $failures, $target);
    }

    /** The same breaker, letting the next request go as the trial where `trial` held it. */
    private function givenBack(bool $trial): self
    {
        return $trial ? new self($this->failures, $this->trips, $this->openUntil, null, $this->target) : $this;
    }

    /**
     * Opened for `pause` milliseconds from `now`, or for the pause it is in where that ends later.
     * The trial that came to this holds it no longer; another that is out keeps holding it, so that
     * no second goes while its answer may still come.
     */
    private function opened(int $now, int $pause, bool $trial, int $failures, ?Target $target): self
    {
        $until = min($now + min($pause, self::MOST_INSTANT), self::MOST_INSTANT);

        return new self(
            $failures,
            min($this->trips + 1, self::MOST_COUNT),
            max($this->openUntil ?? $until, $until),
            $trial || $this->openUntil === null ? null : $this->trialUntil,
            $target,
        );
    }

    /** `now`, held to the instants a breaker holds: one before 1970 is 1970. */
    private static function instant(int $now): int
    {
        return max(0, min($now, self::MOST_INSTANT));
    }

    /**
     * The count at `key` of a kept breaker, which it holds.
     *
     * @param array<array-key, mixed> $kept
     *
     * @throws UnreadableBreaker where it is none
     */
    private static function count(#[SensitiveParameter] array $kept, #[SensitiveParameter] string $key): int
    {
        return self::number($kept, $key, self::MOST_COUNT)
            ?? throw new UnreadableBreaker("a kept breaker holds its {$key}");
    }

    /**
     * The number at `key` of a kept breaker, from 0 to `most`, or null where it is null or left out.
     *
     * @param array<array-key, mixed> $kept
     *
     * @throws UnreadableBreaker where it is neither
     */
    private static function number(
        #[SensitiveParameter]
        array $kept,
        #[SensitiveParameter]
        string $key,
        int $most,
    ): ?int {
        $value = $kept[$key] ?? null;
        if ($value !== null && (!\is_int($value) || $value < 0 || $value > $most)) {
            $shown = \is_string($value) ? self::excerpt($value) : (\is_scalar($value)
                ? json_encode($value, JSON_PRESERVE_ZERO_FRACTION)
                : get_debug_type($value));
            throw new UnreadableBreaker("a kept breaker's {$key} is a number from 0 to {$most}, not {$shown}");
        }

        return $value;
    }

    /**
     * A kept text as a refusal quotes it: by its first {@see Breaker::SHOWN} characters, so that no
     * store's value makes the message long.
     */
    private static function excerpt(#[SensitiveParameter] string $value): string
    {
        $text = Utf8::lossy($value);
        $cut = Utf8::first($text, self::SHOWN);

        return json_encode($cut, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE) . ($cut === $text ? '' : '…');
    }
}
