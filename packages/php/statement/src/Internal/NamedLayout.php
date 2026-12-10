<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use Lunarlight\Csv\Row;
use SensitiveParameter;

/**
 * Where each fact of a profile stands in a file whose header is the one it was given.
 *
 * @internal
 */
final readonly class NamedLayout
{
    private int $date;

    private ?int $valueDate;

    /** @var array{signed: int}|array{amount: int, indicator: int, out: string, into: ?string} */
    private array $figures;

    private ?int $currency;

    private ?int $fee;

    /** @var list<int> */
    private array $description;

    private ?int $name;

    private ?int $account;

    private ?int $ownAccount;

    private ?int $reference;

    private ?int $kind;

    private ?int $state;

    /** @param list<string> $headers */
    public function __construct(
        private Named $profile,
        #[SensitiveParameter]
        private array $headers,
        NamedColumns $columns,
    ) {
        $amounts = $profile->amounts;
        $this->figures = match (true) {
            isset($amounts['signed']) => ['signed' => $columns->index($amounts['signed'])],
            default => [
                'amount' => $columns->index($amounts['amount']),
                'indicator' => $columns->index($amounts['indicator']),
                'out' => Text::lower($amounts['out']),
                'into' => $amounts['into'] === null ? null : Text::lower($amounts['into']),
            ],
        };
        $this->currency = isset($profile->currency['column']) ? $columns->index($profile->currency['column']) : null;
        $this->date = $columns->index($profile->date);
        $this->valueDate = $columns->optional($profile->valueDate);
        $this->fee = $columns->optional($profile->fee);
        $this->description = array_map($columns->index(...), $profile->description);
        $this->name = $columns->optional($profile->name);
        $this->account = $columns->optional($profile->account);
        $this->ownAccount = $columns->optional($profile->ownAccount);
        $this->reference = $columns->optional($profile->reference);
        $this->kind = $columns->optional($profile->kind);
        $this->state = $columns->optional($profile->state[0] ?? null);
    }

    /**
     * The account a row is of, and its entry, or nothing where the row is not booked.
     *
     * @return array{?string, ?Entry}
     */
    public function entry(Row $row): array
    {
        $line = $row->line;
        $told = static fn(?int $column): ?string => $column === null ? null : Text::stated($row->cell($column));
        $own = $told($this->ownAccount);
        $state = $told($this->state);
        if ($this->profile->state !== null && $state !== null && !\in_array($state, $this->profile->state[1], true)) {
            return [$own, null];
        }
        $pattern = $this->profile->datePattern;
        $day = static function (int $column) use ($row, $line, $pattern): ?string {
            $written = Text::stated($row->cell($column));

            return $written === null ? null : Flaw::sure(Day::patterned($pattern, $written), $line);
        };
        $on = $day($this->date) ?? throw Refused::noDate($line);
        $denomination = $this->profile->currency;
        $currency = (
            isset($denomination['fixed'])
                ? $denomination['fixed']
                : Money::currency($told($this->currency) ?? '')
        ) ?? throw Refused::badCurrency($line);
        $figure = $this->amount($row, $currency);
        $made = new Entry($on, $figure);
        $made->valueDate = $this->valueDate === null ? null : $day($this->valueDate);
        $fee = $told($this->fee);
        if ($fee !== null) {
            $charged = Flaw::sure(Amount::loose($fee, $this->profile->decimal, $currency), $line);
            $moved = Money::of($figure->minor - $charged->minor, $currency) ?? throw Refused::amountOutOfRange($line);
            $made->settled = $charged->minor === 0 ? null : $moved;
        }
        $made->counterparty = Entry::party($told($this->name), $told($this->account), null);
        $described = [];
        foreach ($this->description as $column) {
            $part = $told($column);
            if ($part !== null) {
                $described[] = Text::collapse($part);
            }
        }
        $made->remittance = Text::stated(implode(' / ', $described));
        $made->bankReference = $told($this->reference);
        $made->kind = $told($this->kind);
        foreach ($this->headers as $at => $header) {
            if (isset($row->cells()[$at])) {
                $made->note(Text::trim($header), $row->cells()[$at]);
            }
        }

        return [$own, $made];
    }

    private function amount(Row $row, #[SensitiveParameter] string $currency): Money
    {
        $line = $row->line;
        $decimal = $this->profile->decimal;
        $figure = static fn(int $column): Money => Flaw::sure(
            Amount::loose($row->cell($column), $decimal, $currency),
            $line,
        );
        $figures = $this->figures;
        if (isset($figures['signed'])) {
            return $figure($figures['signed']);
        }
        $says = Text::lower(Text::trim($row->cell($figures['indicator'])));
        $out = $says === $figures['out'];
        if (!$out && $figures['into'] !== null && $says !== $figures['into']) {
            throw Refused::badDirection($line);
        }

        return $figure($figures['amount'])->directed($out);
    }
}
