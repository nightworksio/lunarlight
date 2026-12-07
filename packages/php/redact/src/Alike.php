<?php

declare(strict_types=1);

namespace Lunarlight\Redact;

use JsonException;
use SensitiveParameter;
use stdClass;

/**
 * Which values are held to their shape alone, where a recorded body is compared with what was
 * taken again.
 *
 * An id the service minted, or the moment it answered, differs every time, and a test that
 * compares them as text fails every time. So such a value is held to its shape alone: a UUID
 * stands for any UUID, a moment for any moment. The same holds inside a string that holds JSON,
 * which a service writes where it stores a document of its own.
 *
 * Made with nothing, it holds a UUID, 32 hexadecimal digits and an RFC 3339 moment to their
 * shapes, which are the values a service most often makes afresh. {@see self::exact()} holds
 * every value to itself.
 */
final readonly class Alike
{
    /** How many lists and objects deep a document in a string is read: as the Rust crate's JSON reader reads. */
    private const int DEEPEST = 127;

    private const string UUID = '/^[0-9A-Fa-f]{8}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{12}$/D';

    private const string MOMENT = '/^(\d{4})-(\d\d)-(\d\d)[Tt](\d\d):(\d\d):(\d\d)(?:\.\d+)?(?:[Zz]|[+-](\d\d):(\d\d))$/D';

    /** @var list<int> the lengths of the runs of hexadecimal digits that are held to their shape */
    private array $hex;

    /** @param list<int> $hex */
    public function __construct(private bool $uuids = true, #[SensitiveParameter] array $hex = [32], private bool $moments = true)
    {
        $this->hex = $hex;
    }

    /** Every value held to itself. */
    public static function exact(): self
    {
        return new self(false, [], false);
    }

    /**
     * The same, holding a UUID, hyphenated, to its shape: 8, 4, 4, 4 and 12 hexadecimal digits of
     * either case, of any version.
     */
    public function uuids(): self
    {
        return new self(true, $this->hex, $this->moments);
    }

    /**
     * The same, holding a text of `digits` hexadecimal digits of either case to its shape. A run
     * of another length is another shape.
     */
    public function hex(int $digits): self
    {
        return new self($this->uuids, [...$this->hex, $digits], $this->moments);
    }

    /**
     * The same, holding a moment as RFC 3339 writes one to its shape: a date, `T`, a time to the
     * second with a fraction or none, and `Z` or an offset, whichever offset it is at.
     */
    public function moments(): self
    {
        return new self($this->uuids, $this->hex, true);
    }

    /**
     * Where `taken` first differs from `held`, or nothing where they are alike.
     *
     * Both are JSON as `json_decode` answers it without `associative`: an object is a
     * `stdClass`, or an array that is no list. They are alike where each value is the same, but
     * for a text of a shape in both, and a text that holds a JSON list or object in both whose
     * documents are alike. A number is the same number however it is written: `1` and `1.0` are
     * alike. An object's members are compared in the order of their names, by their bytes, and a
     * list's items in their order, so the first difference is the same in every language.
     *
     * A value is read with a stack of its own, however deep it is.
     */
    public function difference(#[SensitiveParameter] mixed $held, #[SensitiveParameter] mixed $taken): ?Difference
    {
        $pointers = $this->first($held, $taken);

        return $pointers === null ? null : new Difference($pointers);
    }

    /**
     * The pointers of the first difference.
     *
     * @return ?list<string>
     */
    private function first(#[SensitiveParameter] mixed $held, #[SensitiveParameter] mixed $taken): ?array
    {
        // A comparison still to be made, or, without the values, a difference found while the
        // values before it were still to be compared.
        $unread = [[$held, $taken, '', true]];
        while (($step = array_pop($unread)) !== null) {
            [$held, $taken, $at, $compared] = $step;
            if (!$compared) {
                return [$at];
            }
            $held = self::read($held);
            $taken = self::read($taken);
            if (\is_string($held) && \is_string($taken)) {
                $within = $this->texts($held, $taken);
                if ($within !== null) {
                    return [$at, ...$within];
                }
            } elseif (\is_array($held) && \is_array($taken)) {
                if (\count($held) !== \count($taken)) {
                    $unread[] = [null, null, $at . '/' . min(\count($held), \count($taken)), false];
                }
                for ($index = min(\count($held), \count($taken)) - 1; $index >= 0; --$index) {
                    $unread[] = [$held[$index], $taken[$index], "{$at}/{$index}", true];
                }
            } elseif ($held instanceof stdClass && $taken instanceof stdClass) {
                $one = (array) $held;
                $other = (array) $taken;
                $names = array_map(strval(...), array_keys($one + $other));
                rsort($names, SORT_STRING);
                foreach ($names as $name) {
                    $place = $at . '/' . strtr($name, ['~' => '~0', '/' => '~1']);
                    $unread[] = \array_key_exists($name, $one) && \array_key_exists($name, $other)
                        ? [$one[$name], $other[$name], $place, true]
                        : [null, null, $place, false];
                }
            } elseif (!self::same($held, $taken)) {
                return [$at];
            }
        }

        return null;
    }

    /**
     * A list as a list, and an object, whichever way PHP holds it, as a `stdClass`.
     *
     * @return ($value is array ? list<mixed>|stdClass : mixed)
     */
    private static function read(#[SensitiveParameter] mixed $value): mixed
    {
        return \is_array($value) && !array_is_list($value) ? (object) $value : $value;
    }

    /** Whether two values that are neither texts, lists nor both objects are the same. */
    private static function same(#[SensitiveParameter] mixed $held, #[SensitiveParameter] mixed $taken): bool
    {
        if ((\is_int($held) || \is_float($held)) && (\is_int($taken) || \is_float($taken))) {
            // Equal as numbers, so that `-0.0` is `0`, as every language has it.
            return \is_int($held) && \is_int($taken) ? $held === $taken : (float) $held === (float) $taken;
        }

        return $held === $taken;
    }

    /**
     * Nothing where two texts are alike, and otherwise the pointers within them that differ.
     *
     * @return ?list<string>
     */
    private function texts(#[SensitiveParameter] string $held, #[SensitiveParameter] string $taken): ?array
    {
        $shape = $this->shape($held);
        if ($held === $taken || ($shape !== null && $this->shape($taken) === $shape)) {
            return null;
        }
        $one = self::documented($held);
        $other = self::documented($taken);

        return $one === null || $other === null ? [] : $this->first($one[0], $other[0]);
    }

    /** The shape `text` takes, where it is one held to its shape. */
    private function shape(#[SensitiveParameter] string $text): ?string
    {
        return match (true) {
            $this->uuids && preg_match(self::UUID, $text) === 1 => 'uuid',
            \in_array(\strlen($text), $this->hex, true) && ($text === '' || ctype_xdigit($text)) => 'hex:' . \strlen($text),
            $this->moments && self::moment($text) => 'moment',
            default => null,
        };
    }

    /**
     * The JSON list or object `text` holds, where it holds one the Rust crate reads too: no deeper
     * than it reads, and no number past the largest there is.
     *
     * @return ?array{mixed}
     */
    private static function documented(#[SensitiveParameter] string $text): ?array
    {
        try {
            // PHP counts the value around the lists and objects as a level of its own.
            $value = json_decode($text, false, self::DEEPEST + 1, JSON_THROW_ON_ERROR);
        } catch (JsonException) {
            return null;
        }
        if (!\is_array($value) && !$value instanceof stdClass) {
            return null;
        }
        $unread = [$value];
        while ($unread !== []) {
            $next = array_pop($unread);
            if (\is_float($next) && !is_finite($next)) {
                return null;
            }
            if (\is_array($next) || $next instanceof stdClass) {
                array_push($unread, ...array_values((array) $next));
            }
        }

        return [$value];
    }

    /**
     * Whether `text` is an RFC 3339 `date-time`, a day that is in the calendar and a time that is
     * on the clock, a leap second included.
     */
    private static function moment(#[SensitiveParameter] string $text): bool
    {
        if (preg_match(self::MOMENT, $text, $groups) !== 1) {
            return false;
        }
        // The number of a group, which is 0 for an offset that is `Z`.
        $number = static fn(int $group): int => (int) ($groups[$group] ?? 0);
        [$year, $month, $day] = [$number(1), $number(2), $number(3)];

        return $month >= 1 && $month <= 12 && $day >= 1 && $day <= self::days($year, $month)
            && $number(4) < 24 && $number(5) < 60 && $number(6) <= 60 && $number(7) < 24 && $number(8) < 60;
    }

    /** How many days `month` of `year` has. */
    private static function days(int $year, int $month): int
    {
        return match ($month) {
            2 => $year % 4 === 0 && ($year % 100 !== 0 || $year % 400 === 0) ? 29 : 28,
            4, 6, 9, 11 => 30,
            default => 31,
        };
    }
}
