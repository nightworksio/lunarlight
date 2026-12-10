<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use Lunarlight\Bytes\Lists;
use Lunarlight\Csv\Row;
use SensitiveParameter;

/**
 * A profile of a CSV that names no columns, by the places of its columns, counted from zero.
 *
 * @internal
 */
final readonly class Positional
{
    /**
     * @param non-empty-list<string> $header the first cells of a header row some exports of it
     *                                       open with
     * @param list<int> $widths how many cells a row may have
     * @param string $fallback the currency of a row that names none
     * @param list<int> $description
     * @param string $wrapper what the export wraps a description in, inside its quotes
     */
    public function __construct(
        #[SensitiveParameter]
        public string $delimiter,
        #[SensitiveParameter]
        public array $header,
        #[SensitiveParameter]
        public array $widths,
        #[SensitiveParameter]
        public string $datePattern,
        public int $booked,
        public ?int $valueDate,
        public ?int $ownAccount,
        public ?int $account,
        public ?int $name,
        public ?int $currency,
        #[SensitiveParameter]
        public string $fallback,
        public int $amount,
        #[SensitiveParameter]
        public string $decimal,
        public ?int $reference,
        #[SensitiveParameter]
        public array $description,
        #[SensitiveParameter]
        public string $wrapper,
    ) {}

    public static function asn(): self
    {
        return new self(
            ',',
            ['Datum', 'Je rekening'],
            [19, 20],
            'DD-MM-YYYY',
            0,
            12,
            1,
            2,
            3,
            9,
            'EUR',
            10,
            '.',
            15,
            [16, 17],
            "'",
        );
    }

    /** Whether `first` is the first row of an export of this profile. */
    public function recognises(Row $first): bool
    {
        $day = Day::patterned($this->datePattern, Text::trim($first->cell($this->booked)));
        $figure = Amount::exact($first->cell($this->amount), $this->decimal, $this->fallback);
        $row = \in_array(\count($first->cells()), $this->widths, true) && !$day instanceof Flaw
            && !$figure instanceof Flaw;

        return $this->headed($first) || $row;
    }

    /**
     * Every statement of the CSV `bytes`, read by this profile.
     *
     * @return list<Open>
     */
    public function read(#[SensitiveParameter] string $bytes, Limits $limits): array
    {
        $limits->admit($bytes);
        $found = array_values(
            Lists::filter(
                Rows::all(Text::decode($bytes), $this->delimiter, $limits),
                static fn(Row $row): bool => !$row->isBlank(),
            ),
        );
        $headed = $found !== [] && $this->headed($found[0]);
        $body = $headed ? \array_slice($found, 1) : $found;
        $wide = $body !== [] && \in_array(\count($body[0]->cells()), $this->widths, true);
        if (!$wide && (!$headed || $body !== [])) {
            throw Refused::notThisFormat();
        }
        $filed = new Filed();
        foreach ($body as $count => $row) {
            $limits->admitEntries($count + 1);
            if (!\in_array(\count($row->cells()), $this->widths, true)) {
                throw Refused::raggedRow($row->line);
            }
            [$own, $entry] = $this->booked($row);
            $filed->file($own, $entry);
        }

        return $filed->finish();
    }

    private function unwrapped(#[SensitiveParameter] string $written): string
    {
        $trimmed = Text::trim($written);
        $wrapper = $this->wrapper;
        // The wrapper ends what is left after the one it starts with, so a wrapper alone is kept.
        $inside = str_starts_with($trimmed, $wrapper) ? substr($trimmed, \strlen($wrapper)) : null;

        return $inside !== null && str_ends_with($inside, $wrapper) ? substr($inside, 0, -\strlen($wrapper)) : $trimmed;
    }

    private function headed(Row $row): bool
    {
        // Every profile names a header, so none is read as one that names nothing.
        if (\count($row->cells()) < \count($this->header)) {
            return false;
        }
        foreach ($this->header as $at => $name) {
            if (Text::trim($row->cell($at)) !== $name) {
                return false;
            }
        }

        return true;
    }

    /** @return array{?string, Entry} */
    private function booked(Row $row): array
    {
        $line = $row->line;
        $told = static fn(?int $column): ?string => $column === null ? null : Text::stated($row->cell($column));
        $pattern = $this->datePattern;
        $day = static function (int $column) use ($row, $line, $pattern): ?string {
            $written = Text::stated($row->cell($column));

            return $written === null ? null : Flaw::sure(Day::patterned($pattern, $written), $line);
        };
        $on = $day($this->booked) ?? throw Refused::noDate($line);
        $written = $told($this->currency);
        $currency = ($written === null ? $this->fallback : Money::currency($written))
            ?? throw Refused::badCurrency($line);
        $made = new Entry($on, Flaw::sure(Amount::exact($row->cell($this->amount), $this->decimal, $currency), $line));
        $made->valueDate = $this->valueDate === null ? null : $day($this->valueDate);
        $made->counterparty = Entry::party($told($this->name), $told($this->account), null);
        $described = [];
        foreach ($this->description as $column) {
            $part = Text::collapse($this->unwrapped($row->cell($column)));
            if ($part !== '') {
                $described[] = $part;
            }
        }
        $made->remittance = Text::stated(implode(' / ', $described));
        $made->bankReference = $told($this->reference);
        foreach ($row->cells() as $at => $written) {
            $made->note(\sprintf('column_%02d', $at), $written);
        }

        return [$told($this->ownAccount), $made];
    }
}
