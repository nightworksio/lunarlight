<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use Lunarlight\Bytes\Lists;
use Lunarlight\Csv\Row;
use SensitiveParameter;

/**
 * Reading the activity export of a PayPal account.
 *
 * PayPal writes one row per event and several events per payment: the payment itself, a hold placed
 * and released around it, and for a payment in another currency two rows that convert the money. A
 * ledger wants the payment once, with what it cost the wallet, so the rows are rolled up:
 *
 * - A hold, an authorisation or a reserve moves nothing in the end, and is counted as not booked.
 * - A conversion row belongs to the payment its `Reference Txn ID` names. The leg in the wallet's
 *   currency becomes the payment's `settled`, and the payment keeps the amount it was made in.
 * - Which currency the wallet holds is only ever what the file shows. A payment the file decides
 *   nothing for keeps the amount of its row, and its line is listed as unsettled; so do two
 *   payments under one reference that conversion rows name.
 * - A conversion row whose payment is not in the file is an entry of its own, counted as orphaned.
 * - A fee is an entry of its own, after the payment it was charged for.
 * - A payment whose amount or day cannot be read is left out with its conversions, and its line is
 *   listed as unreadable.
 *
 * The export is written in the language of the account, so it is read by a language profile, of
 * which Dutch is the one there is. A row of an event the profile does not know refuses the file.
 *
 * An entry's `raw` holds every cell of the payment's row that holds anything, by its header, and
 * `conversion_ids`, the references of the conversion rows folded into it.
 *
 * @internal
 */
final class PayPal
{
    /** Whether `header` is the header of a PayPal export in a language there is a profile of. */
    public static function speaks(Row $header): bool
    {
        return PayPalLanguage::of(array_map(Text::trim(...), $header->cells())) !== null;
    }

    /**
     * The one statement of the PayPal export `bytes`.
     *
     * @return list<Open>
     */
    public static function read(#[SensitiveParameter] string $bytes, Limits $limits): array
    {
        $limits->admit($bytes);
        $found = Lists::filter(
            Rows::all(Text::decode($bytes), ',', $limits),
            static fn(Row $row): bool => !$row->isBlank(),
        );
        // Taking the header off numbers the rows left from 0, as their count is read below.
        $header = array_shift($found) ?? throw Refused::notThisFormat();
        // PayPal pads some headers with a space, and not the same ones in every export.
        $headers = array_map(Text::trim(...), $header->cells());
        $spoken = PayPalLanguage::of($headers);
        if ($spoken === null) {
            $paypal = \in_array(PayPalLanguage::REFERENCE, $headers, true);
            throw $paypal ? Refused::unsupportedLanguage() : Refused::notThisFormat();
        }
        $columns = new PayPalColumns($spoken, $headers);
        $lines = [];
        $held = 0;
        foreach ($found as $count => $row) {
            $limits->admitEntries($count + 1);
            if (\count($row->cells()) !== \count($header->cells())) {
                throw Refused::raggedRow($row->line);
            }
            $event = $columns->told($row, $spoken->event);
            if ($event === null) {
                continue;
            }
            if (\in_array($event, $spoken->holds, true)) {
                ++$held;

                continue;
            }
            $conversion = \in_array($event, $spoken->conversions, true);
            if (!$conversion && !\in_array($event, $spoken->payments, true)) {
                throw Refused::unknownEvent($row->line);
            }
            $lines[] = new PayPalLine(
                $row,
                $conversion,
                $columns->told($row, $spoken->id),
                $columns->told($row, PayPalLanguage::REFERENCE),
            );
        }

        return [new PayPalRollup($columns, $lines)->statement($held)];
    }
}
