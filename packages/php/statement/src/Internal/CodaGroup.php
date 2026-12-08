<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

/**
 * A record of a CODA movement with detail number `0000`, and the records after it that are parts
 * of it.
 *
 * @internal
 */
final class CodaGroup
{
    /** @var list<CodaMovement> */
    public array $parts = [];

    public function __construct(public readonly CodaMovement $total) {}

    /** The movement the next record about a movement adds to: the last part, or the total. */
    public function last(): CodaMovement
    {
        return $this->parts === [] ? $this->total : $this->parts[\count($this->parts) - 1];
    }

    /**
     * Its entries: the transactions a total gathers where they add up to it, each a payment of its
     * own, and otherwise the total, once and whole.
     *
     * @return list<Entry>
     */
    public function entries(): array
    {
        $made = $this->transactions();
        if (
            $made !== null
            && Total::of(
                array_map(static fn(CodaMovement $part): int => $part->entry->amount->minor, $made),
            )->is($this->total->entry->amount->minor)
        ) {
            return array_map(static fn(CodaMovement $part): Entry => $part->booked(), $made);
        }
        $this->total->details = \count($this->parts);

        return [$this->total->booked()];
    }

    /**
     * The transactions a total of its kind gathers out of its parts, where it gathers any.
     *
     * @return ?list<CodaMovement>
     */
    private function transactions(): ?array
    {
        $own = match ($this->total->kind) {
            '1' => ['5'],
            '2' => ['6', '7'],
            default => null,
        };
        // A total with nothing after it gathers nothing that could be booked in its place.
        if ($own === null || $this->parts === []) {
            return null;
        }
        $made = [];
        foreach ($this->parts as $part) {
            if (\in_array($part->kind, $own, true)) {
                $made[] = $part;

                continue;
            }
            $detailed = $made === [] ? null : $made[\count($made) - 1];
            if ($detailed === null || $part->kind !== '9' || $detailed->kind !== '7') {
                return null;
            }
            ++$detailed->details;
        }

        return $made;
    }
}
