<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use Lunarlight\Bytes\Lists;
use Lunarlight\Csv\Row;
use SensitiveParameter;

/**
 * The payments of a PayPal export, each with the conversion rows that belong to it folded in.
 *
 * @internal
 */
final class PayPalRollup
{
    /** @var list<int> the lines that could not be read */
    private array $unreadable = [];

    /** @var list<int> the lines of the converted payments whose wallet side the file does not say */
    private array $unsettled = [];

    /** @var array<string, int> the references of the payments, and how many payments have each */
    private array $payments = [];

    /** @var array<string, int> where the first payment of each reference is */
    private array $first = [];

    /** @var array<string, list<PayPalLine>> the conversion rows folded into the payment of each reference */
    private array $folded = [];

    /** @param list<PayPalLine> $lines */
    public function __construct(
        private readonly PayPalColumns $columns,
        #[SensitiveParameter]
        private readonly array $lines,
    ) {
        foreach ($lines as $index => $line) {
            if (!$line->conversion && $line->id !== null) {
                $this->payments[$line->id] = ($this->payments[$line->id] ?? 0) + 1;
                $this->first[$line->id] ??= $index;
            }
        }
        foreach ($lines as $line) {
            $parent = $this->parent($line);
            if ($parent !== null) {
                $this->folded[$parent][] = $line;
            }
        }
    }

    /**
     * The wallet's currency, as the legs of a payment in `native` show it: a leg that restates the
     * payment, and other legs all in one other currency.
     *
     * @param list<Money> $legs
     */
    private static function wallet(#[SensitiveParameter] string $native, #[SensitiveParameter] array $legs): ?string
    {
        $restated = Lists::any($legs, static fn(Money $leg): bool => $leg->currency === $native);
        $others = array_values(
            Lists::filter(
                Lists::map(static fn(Money $leg): string => $leg->currency, $legs),
                static fn(#[SensitiveParameter] string $other): bool => $other !== $native,
            ),
        );
        $first = $others[0] ?? null;

        return $restated && $first !== null
            && Lists::all($others, static fn(
                #[SensitiveParameter]
                string $other,
            ): bool => $other === $first) ? $first : null;
    }

    /** The one statement of the export, with `held` rows not booked. */
    public function statement(int $held): Open
    {
        $read = new Open();
        $wallet = $this->fileWallet();
        $orphans = 0;
        foreach ($this->lines as $index => $line) {
            if ($this->parent($line) !== null) {
                continue;
            }
            $entries = $this->entries($index, $line, $wallet);
            if ($entries === null) {
                $this->unreadable[] = $line->row->line;
            } else {
                $orphans += $line->conversion ? 1 : 0;
                array_push($read->entries, ...$entries);
            }
        }
        sort($this->unreadable);
        if ($held > 0) {
            $read->remarks[] = ['not_booked' => ['count' => $held]];
        }
        if ($orphans > 0) {
            $read->remarks[] = ['orphaned' => ['count' => $orphans]];
        }
        if ($this->unsettled !== []) {
            $read->remarks[] = ['unsettled' => ['lines' => $this->unsettled]];
        }
        if ($this->unreadable !== []) {
            $read->remarks[] = ['unreadable' => ['lines' => $this->unreadable]];
        }

        return $read;
    }

    /** The reference of the payment a conversion row is folded into, where that is in the file. */
    private function parent(PayPalLine $line): ?string
    {
        $reference = $line->reference;
        if (!$line->conversion || $reference === null) {
            return null;
        }

        return isset($this->payments[$reference]) && $line->id !== $reference ? $reference : null;
    }

    /** Whether more payments than one have the reference conversion rows name. */
    private function contested(PayPalLine $line): bool
    {
        return !$line->conversion && $line->id !== null && isset($this->folded[$line->id])
            && $this->payments[$line->id] > 1;
    }

    /**
     * The conversion rows of the payment at `index`, which only the first under its reference has.
     *
     * @return list<PayPalLine>
     */
    private function conversions(int $index, PayPalLine $line): array
    {
        if ($line->conversion || $line->id === null || $this->first[$line->id] !== $index) {
            return [];
        }

        return $this->folded[$line->id] ?? [];
    }

    /** The wallet's currency, where every payment of the file that shows one shows the same. */
    private function fileWallet(): ?string
    {
        $seen = [];
        foreach ($this->lines as $index => $line) {
            $native = $this->columns->gross($line->row)?->currency;
            if ($native === null) {
                continue;
            }
            $legs = [];
            foreach ($this->conversions($index, $line) as $leg) {
                $gross = $this->columns->gross($leg->row);
                if ($gross !== null) {
                    $legs[] = $gross;
                }
            }
            $wallet = self::wallet($native, $legs);
            if ($wallet !== null) {
                $seen[] = $wallet;
            }
        }
        $first = $seen[0] ?? null;

        return Lists::all($seen, static fn(
            #[SensitiveParameter]
            string $other,
        ): bool => $other === $first) ? $first : null;
    }

    /** What was charged beside `gross`: what the net leaves of it, or the fee column. */
    private function fee(Row $row, Money $gross): Money|false|null
    {
        $language = $this->columns->language;
        $net = $this->columns->figure($row, $language->net);
        if ($net instanceof Money) {
            return Money::of($net->minor - $gross->minor, $gross->currency) ?? false;
        }

        return $this->columns->figure($row, $language->fee);
    }

    /**
     * The entries of the payment at `index`, or nothing where it cannot be read.
     *
     * @return ?list<Entry>
     */
    private function entries(int $index, PayPalLine $line, #[SensitiveParameter] ?string $wallet): ?array
    {
        $language = $this->columns->language;
        $told = fn(#[SensitiveParameter] string $header): ?string => $this->columns->told($line->row, $header);
        $written = $told($language->date);
        $booked = $written === null ? null : Flaw::ok(Day::slashed($written));
        $gross = $this->columns->gross($line->row);
        if ($booked === null || $gross === null) {
            return null;
        }
        $fee = $this->fee($line->row, $gross);
        if ($fee === false) {
            return null;
        }
        $native = $gross->currency;
        $conversions = $this->conversions($index, $line);
        $legs = [];
        $lost = [];
        foreach ($conversions as $leg) {
            $read = $this->columns->gross($leg->row);
            if ($read === null) {
                $lost[] = $leg->row->line;
            } else {
                $legs[] = $read;
            }
        }
        // The payment's own conversion says most, and the rest of the file speaks where it does
        // not. Where neither does, nothing is assumed.
        $held = self::wallet($native, $legs) ?? $wallet;
        $home = array_filter($legs, static fn(Money $leg): bool => $leg->currency === $held);
        $away = array_filter($legs, static fn(Money $leg): bool => $leg->currency !== $held);
        // Only a single leg says what one payment came to.
        $single = static fn(Money ...$legs): ?Money => \count($legs) === 1 ? $legs[0]->directed(
            $gross->minor < 0,
        ) : null;

        $contested = $this->contested($line);
        $made = new Entry($booked, $gross);
        if ($contested) {
            // Which of the payments under this reference the conversion belongs to is not in the
            // file.
        } elseif ($held === $native) {
            // The row is the wallet's side of the payment, and the conversion says what it was for.
            $paid = $single(...$away);
            if ($paid !== null) {
                $made->settled = $gross;
                $made->amount = $paid;
            }
        } elseif (array_all($away, static fn(Money $leg): bool => $leg->currency === $native)) {
            // Beside the leg in the wallet's currency there is at most the one that restates the
            // payment. A leg in a third currency would make this a conversion of something else.
            $made->settled = $single(...$home);
        }
        $converted = $contested || $legs !== [];
        $made->kind = $told($language->event);
        $made->bankReference = $line->id;
        $made->counterparty = Entry::party($told($language->name), $told($language->account), null);
        foreach ($this->columns->headers as $at => $header) {
            if (isset($line->row->cells()[$at])) {
                $made->note($header, $line->row->cells()[$at]);
            }
        }
        $ids = Lists::filter(
            array_map(static fn(PayPalLine $leg): ?string => $leg->id, $conversions),
            static fn(#[SensitiveParameter] ?string $id): bool => $id !== null,
        );
        $made->note('conversion_ids', implode(' ', $ids));
        $booking = [$made];
        if ($fee !== null && $fee->minor !== 0) {
            $charged = new Entry($booked, $fee);
            $charged->kind = $language->fee;
            $charged->bankReference = $made->bankReference;
            $charged->counterparty = $made->counterparty;
            $booking[] = $charged;
        }
        array_push($this->unreadable, ...$lost);
        if ($converted && $made->settled === null) {
            $this->unsettled[] = $line->row->line;
        }

        return $booking;
    }
}
