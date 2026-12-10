<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use Lunarlight\Bytes\Lists;
use Lunarlight\Csv\Row;
use SensitiveParameter;

/**
 * A profile of a CSV whose first row names its columns, which says which column holds what.
 *
 * @internal
 */
final readonly class Named
{
    /**
     * @param list<string> $signature the columns whose names tell this export from another
     * @param array{signed: string}|array{
     *     amount: string,
     *     indicator: string,
     *     out: string,
     *     into: ?string,
     * } $amounts one column, signed; or one column, unsigned, and one that says which way it went
     * @param array{fixed: string}|array{column: string} $currency the currency of every row, or
     *                                                             the column that names it
     * @param list<string> $description
     * @param ?array{string, list<string>} $state the column that says whether a row is booked,
     *                                            and the states that say it is
     */
    public function __construct(
        #[SensitiveParameter]
        public string $delimiter = ',',
        #[SensitiveParameter]
        public array $signature = [],
        #[SensitiveParameter]
        public string $date = 'Date',
        #[SensitiveParameter]
        public string $datePattern = 'YYYY-MM-DD',
        #[SensitiveParameter]
        public ?string $valueDate = null,
        #[SensitiveParameter]
        public array $amounts = ['signed' => 'Amount'],
        #[SensitiveParameter]
        public string $decimal = '.',
        #[SensitiveParameter]
        public array $currency = ['fixed' => 'EUR'],
        #[SensitiveParameter]
        public ?string $fee = null,
        #[SensitiveParameter]
        public array $description = [],
        public ?string $name = null,
        #[SensitiveParameter]
        public ?string $account = null,
        #[SensitiveParameter]
        public ?string $ownAccount = null,
        #[SensitiveParameter]
        public ?string $reference = null,
        public ?string $kind = null,
        #[SensitiveParameter]
        public ?array $state = null,
    ) {}

    public static function ingNl(): self
    {
        return new self(
            signature: ['Datum', 'Naam / Omschrijving', 'Af Bij', 'Bedrag (EUR)'],
            date: 'Datum',
            datePattern: 'YYYYMMDD',
            amounts: ['amount' => 'Bedrag (EUR)', 'indicator' => 'Af Bij', 'out' => 'Af', 'into' => 'Bij'],
            decimal: ',',
            description: ['Mededelingen'],
            name: 'Naam / Omschrijving',
            account: 'Tegenrekening',
            ownAccount: 'Rekening',
        );
    }

    public static function n26(): self
    {
        return new self(
            signature: ['Booking Date', 'Partner Name', 'Amount (EUR)'],
            date: 'Booking Date',
            valueDate: 'Value Date',
            amounts: ['signed' => 'Amount (EUR)'],
            description: ['Payment Reference'],
            name: 'Partner Name',
            account: 'Partner Iban',
        );
    }

    public static function revolut(): self
    {
        return new self(
            signature: ['Type', 'Started Date', 'Completed Date', 'Amount', 'Currency', 'State'],
            date: 'Completed Date',
            datePattern: 'YYYY-MM-DD ##:##:##',
            amounts: ['signed' => 'Amount'],
            currency: ['column' => 'Currency'],
            fee: 'Fee',
            name: 'Description',
            kind: 'Type',
            state: ['State', ['COMPLETED']],
        );
    }

    /** Whether `header` is the header of an export of this profile. */
    public function recognises(Row $header): bool
    {
        $columns = new NamedColumns(array_map(NamedColumns::normal(...), $header->cells()));

        return $this->signature !== []
            && array_all($this->signature, static fn(string $name): bool => $columns->find($name) !== null);
    }

    /**
     * Every statement of the CSV `bytes`, read by this profile.
     *
     * @return list<Open>
     */
    public function read(#[SensitiveParameter] string $bytes, Limits $limits): array
    {
        $limits->admit($bytes);
        $found = Lists::filter(
            Rows::all(Text::decode($bytes), $this->delimiter, $limits),
            static fn(Row $row): bool => !$row->isBlank(),
        );
        // Taking the header off numbers the rows left from 0, as their count is read below.
        $header = array_shift($found) ?? throw Refused::notThisFormat();
        $columns = new NamedColumns(array_map(NamedColumns::normal(...), $header->cells()));
        if (!array_all($this->signature, static fn(string $name): bool => $columns->find($name) !== null)) {
            throw Refused::notThisFormat();
        }
        if ($columns->doubled()) {
            throw Refused::duplicateColumn();
        }
        $layout = new NamedLayout($this, $header->cells(), $columns);
        $filed = new Filed();
        foreach ($found as $count => $row) {
            $limits->admitEntries($count + 1);
            if (\count($row->cells()) !== \count($header->cells())) {
                throw Refused::raggedRow($row->line);
            }
            [$own, $entry] = $layout->entry($row);
            $filed->file($own, $entry);
        }

        return $filed->finish();
    }
}
