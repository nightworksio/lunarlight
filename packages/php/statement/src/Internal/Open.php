<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

/**
 * A statement as a reader builds it.
 *
 * @internal
 */
final class Open
{
    /** @var ?array{number: string, currency: ?string} */
    public ?array $account = null;

    public ?string $id = null;

    public ?string $sequence = null;

    /** @var ?array{from: string, to: string} */
    public ?array $period = null;

    public ?Balance $opening = null;

    public ?Balance $closing = null;

    /** @var list<Entry> */
    public array $entries = [];

    /**
     * What was read and is worth knowing, in this order where a statement has several:
     * `closing_unreadable`, then `not_booked`, `orphaned`, `unsettled` and `unreadable`.
     *
     * @var list<string|array<string, array<string, int|list<int>>>>
     */
    public array $remarks = [];

    /**
     * The statement as it is answered, with every key present. Written for JSON, the `raw` of an
     * entry is an object, as it is in every language, where an array would be a list when empty.
     *
     * @return array<string, mixed>
     */
    public function written(bool $json = false): array
    {
        return [
            'account' => $this->account,
            'id' => $this->id,
            'sequence' => $this->sequence,
            'period' => $this->period,
            'opening' => $this->opening?->written(),
            'closing' => $this->closing?->written(),
            'entries' => array_map(static fn(Entry $entry): array => $entry->written($json), $this->entries),
            'remarks' => $this->remarks,
        ];
    }

    /** The period from the opening balance's day to the closing balance's, where it has both. */
    public function spanned(): void
    {
        if ($this->opening !== null && $this->closing !== null) {
            $this->period = ['from' => $this->opening->date, 'to' => $this->closing->date];
        }
    }
}
