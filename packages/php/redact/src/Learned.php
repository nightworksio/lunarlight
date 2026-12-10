<?php

declare(strict_types=1);

namespace Lunarlight\Redact;

use DateTimeInterface;
use LogicException;
use Lunarlight\Bytes\Lists;
use Lunarlight\Clock\Clock;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use SensitiveParameter;
use SensitiveParameterValue;
use ValueError;

/**
 * Values learned while the process runs, and removed from then on.
 *
 * A {@see Redactor} does not change, and a secret often becomes known only after it was made: a
 * token minted at run time, a secret read when it is first needed. This holds them as they come,
 * and hands out a redactor of the rules and every value it holds.
 *
 * A value is held until it can no longer be valid, where a {@see Clock} says when that is, and
 * for as long as the process runs where none does. However many there are, none is let go before
 * its time: a value forgotten to save memory is a value that is written. Past a count the caller
 * chose, that is said once instead.
 *
 * Dumping it names each value it holds and until when, and shows none, and it is not serialised.
 */
final class Learned
{
    /**
     * How long after its expiry a value is still held, in seconds, for a clock that runs behind
     * the one that set it.
     */
    public const int MARGIN = 10 * 60;

    /**
     * How long a value of no known expiry, known only by its sending, is held after it was last
     * sent, in seconds.
     */
    public const int RETAINED = 24 * 60 * 60;

    /**
     * How many values are many unless the caller says otherwise: past it, every value is still
     * held and removed, and {@see self::crowded()} says so once.
     */
    public const int CROWDED = 4096;

    /**
     * The first and the last second there is, since 1970: those the Rust crate's clock holds, so
     * that a time past them is for as long as the process runs in every language.
     */
    private const int FIRST = -377_705_023_201;

    private const int LAST = 253_402_207_200;

    /** For as long as the process runs: after every time there is. */
    private const int EVER = PHP_INT_MAX;

    private const int MICROSECONDS = 1_000_000;

    private int $many = self::CROWDED;

    /** In microseconds. */
    private int $margin = self::MARGIN * self::MICROSECONDS;

    /** In microseconds. */
    private int $retained = self::RETAINED * self::MICROSECONDS;

    private bool $spelled = false;

    private ?Clock $clock = null;

    /** @var list<array{secret: Secret, until: int}> each value, and until when in microseconds since 1970 */
    private array $values = [];

    /** The soonest time a value is held through. */
    private ?int $next = null;

    /** The redactor of the rules and the values, until they change. */
    private ?Redactor $built = null;

    /** Whether more values are held than are many: `not`, `unsaid`, or `said` once. */
    private string $crowded = 'not';

    /**
     * The shapes and the values known from the start, out of every dump's reach: a known value is
     * often handed in as a bare text.
     */
    private readonly SensitiveParameterValue $rules;

    /**
     * Values learned for a redactor of the rules a {@see Redactor} is made of, none of them yet,
     * each left alone where it is shorter than `shortest` characters: a short value stands for
     * every place its characters are.
     *
     * It lets go of no value until it is given a clock, and takes {@see self::CROWDED} values for
     * many. The rules are read when a redactor is first asked for.
     *
     * @param ?list<Shape> $shapes
     * @param array<string|Secret> $known
     *
     * @throws ValueError where `shortest` is below 1
     */
    public function __construct(
        private readonly int $shortest,
        private readonly string $marker = Secret::REDACTED,
        private readonly ?Keys $keys = null,
        #[SensitiveParameter]
        ?array $shapes = null,
        #[SensitiveParameter]
        array $known = [],
    ) {
        self::counted($shortest, 'the shortest value');
        $this->rules = new SensitiveParameterValue([$shapes, $known]);
    }

    /**
     * The same, letting go by `clock` of a value once it can no longer be valid:
     * {@see self::MARGIN} after its expiry where it has one, and {@see self::RETAINED} after it
     * was last sent where it was only sent.
     */
    public function timed(Clock $clock): self
    {
        $this->clock = $clock;

        return $this;
    }

    /** The same, holding a value `seconds` past its expiry. */
    public function margin(int $seconds): self
    {
        $this->margin = $seconds * self::MICROSECONDS;

        return $this;
    }

    /** The same, holding a value that was only sent for `seconds` after it was last sent. */
    public function retained(int $seconds): self
    {
        $this->retained = $seconds * self::MICROSECONDS;

        return $this;
    }

    /**
     * The same, taking `many` values for many.
     *
     * @throws ValueError where `many` is below 1
     */
    public function crowdedPast(int $many): self
    {
        $this->many = self::counted($many, 'how many are many');

        return $this;
    }

    /** The same, removing each value in every {@see Spelling} as well as as it is. */
    public function spelled(): self
    {
        $this->spelled = true;
        $this->built = null;

        return $this;
    }

    /**
     * `secret` held for as long as the process runs, and each line of a value that spans lines
     * on its own as well: a key's lines are written one at a time as often as whole.
     */
    public function keep(Secret $secret): void
    {
        $this->prune();
        foreach (self::parts($secret) as $part) {
            $this->hold($part, self::EVER);
        }
    }

    /**
     * `secret`, which expires at `expires`, held until it can no longer be valid, and each of its
     * lines as well. Without a clock it is held for as long as the process runs.
     */
    public function keepUntil(Secret $secret, DateTimeInterface $expires): void
    {
        $this->prune();
        $until = $this->now() === null ? self::EVER : self::after(self::microseconds($expires), $this->margin);
        foreach (self::parts($secret) as $part) {
            $this->hold($part, $until);
        }
    }

    /**
     * Every secret `text` carries held until it can no longer be valid: a URL or a header as it
     * was sent, which may carry a value that was minted for it. Without a clock each is held for
     * as long as the process runs.
     */
    public function sent(SecretText $text): void
    {
        $this->prune();
        $now = $this->now();
        $until = $now === null ? self::EVER : self::after($now, $this->retained);
        foreach ($text->segments() as $segment) {
            if ($segment instanceof Secret) {
                $this->hold($segment, $until);
            }
        }
    }

    /** How many values are held, where more are held than are many, told once each time it becomes so. */
    public function crowded(): ?int
    {
        $this->prune();
        if ($this->crowded !== 'unsaid') {
            return null;
        }
        $this->crowded = 'said';

        return \count($this->values);
    }

    /**
     * A redactor of the rules and every value held now, made again only where they changed
     * since it was last asked for.
     *
     * @throws InvalidRule where the rules are none a redactor can be made of. Write nothing
     *                     then: what is not redacted is not written.
     */
    public function redactor(): Redactor
    {
        $this->prune();

        /** @var array{?list<Shape>, array<string|Secret>} $rules */
        $rules = $this->rules->getValue();
        [$shapes, $known] = $rules;

        return $this->built ??= new Redactor($this->marker, $this->keys, $shapes, [...$known, ...$this->learned()]);
    }

    /** A gate for every value held now of at least the shortest length. */
    public function gate(): Gate
    {
        $this->prune();

        return new Gate(...$this->learned());
    }

    /** @return array<string, mixed> */
    public function __debugInfo(): array
    {
        $values = Lists::map(
            static fn(
                #[SensitiveParameter]
                array $value,
            ): array => [
                'value' => $value['secret']->redacted(),
                'until' => $value['until'] === self::EVER ? 'ever' : $value['until'],
            ],
            $this->values,
        );
        sort($values);

        return [
            'shortest' => $this->shortest,
            'many' => $this->many,
            'timed' => $this->clock !== null,
            'values' => $values,
        ];
    }

    /** @return never */
    public function __serialize(): array
    {
        throw new LogicException('learned values are not serialised: they are secrets');
    }

    /** @param array<mixed> $data */
    public function __unserialize(#[SensitiveParameter] array $data): never
    {
        throw new LogicException('learned values are not unserialised: learn them again');
    }

    private function now(): ?int
    {
        return $this->clock === null ? null : self::microseconds($this->clock->now());
    }

    /**
     * `secret` held until `until`, or longer where it is held longer, and shown by the name of
     * the one held longest.
     */
    private function hold(Secret $secret, int $until): void
    {
        $value = $secret->expose();
        if (Spelling::blank($value)) {
            return;
        }
        $found = null;
        foreach ($this->values as $at => $held) {
            if ($held['secret']->expose() === $value) {
                $found = $at;
                break;
            }
        }
        if ($found !== null && $this->values[$found]['until'] >= $until) {
            return;
        }
        $this->values[$found ?? \count($this->values)] = ['secret' => $secret, 'until' => $until];
        $this->built = null;
        if ($until !== self::EVER) {
            $this->next = min($this->next ?? $until, $until);
        }
        if (\count($this->values) > $this->many && $this->crowded === 'not') {
            $this->crowded = 'unsaid';
        }
    }

    /**
     * Every value held until a time already past let go, where there is a clock: a value is
     * held through its time.
     */
    private function prune(): void
    {
        $now = $this->now();
        if ($now === null || $this->next === null || $this->next >= $now) {
            return;
        }
        $kept = array_values(Lists::filter($this->values, static fn(
            #[SensitiveParameter]
            array $value,
        ): bool => $value['until'] >= $now));
        if (\count($kept) !== \count($this->values)) {
            $this->built = null;
        }
        $this->values = $kept;
        $timed = array_filter(array_column($kept, 'until'), static fn(int $until): bool => $until !== self::EVER);
        $this->next = $timed === [] ? null : min($timed);
        if (\count($kept) <= $this->many) {
            $this->crowded = 'not';
        }
    }

    /**
     * Each value held of at least the shortest length, in each spelling where it is to be
     * spelled.
     *
     * @return list<Secret>
     */
    private function learned(): array
    {
        $long = [];
        foreach ($this->values as $value) {
            $text = $value['secret']->expose();
            // Its characters: each byte that does not go on one before it.
            if (\strlen($text) - (int) preg_match_all('/[\x80-\xBF]/', $text) >= $this->shortest) {
                $long[] = $value['secret'];
            }
        }

        return $this->spelled ? array_merge([], ...array_map(Spelling::spellings(...), $long)) : $long;
    }

    /**
     * `secret`, and each of its lines where it has more than one, by its name.
     *
     * @return list<Secret>
     */
    private static function parts(Secret $secret): array
    {
        $value = $secret->expose();
        // As Rust's `lines` reads them: a `\r` ends a line only before a `\n`, and the last `\n`
        // ends the last line rather than beginning one.
        $lines = explode("\n", $value);
        if (end($lines) === '') {
            array_pop($lines);
        }
        $parts = [$value];
        foreach ($lines as $at => $line) {
            $ended = $at < \count($lines) - 1 || str_ends_with($value, "\n");
            $line = $ended && str_ends_with($line, "\r") ? substr($line, 0, -1) : $line;
            if ($line !== $value) {
                $parts[] = $line;
            }
        }

        return Lists::map(
            static fn(
                #[SensitiveParameter]
                string $part,
            ): Secret => $secret->name === null ? Secret::of($part) : Secret::named(
                $secret->name,
                $part,
            ),
            $parts,
        );
    }

    /** `count`, where it is 1 or more. */
    private static function counted(int $count, string $what): int
    {
        return $count >= 1 ? $count : throw new ValueError("{$what} is 1 or more, and {$count} is fewer");
    }

    /** `time` in microseconds since 1970, held within a second of the times there are. */
    private static function microseconds(DateTimeInterface $time): int
    {
        $seconds = max(self::FIRST - 1, min(self::LAST + 1, (int) $time->format('U')));

        return $seconds * self::MICROSECONDS + (int) $time->format('u');
    }

    /**
     * The time `by` microseconds after `from`, or for as long as the process runs where that is
     * past the last time there is.
     */
    private static function after(int $from, int $by): int
    {
        $at = $from + $by;

        return $at < self::FIRST * self::MICROSECONDS || $at > self::LAST * self::MICROSECONDS + 999_999
            ? self::EVER
            : $at;
    }
}
