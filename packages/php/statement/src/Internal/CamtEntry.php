<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use Lunarlight\Bytes\Lists;
use SensitiveParameter;

/**
 * Turning one `Ntry` element into the entries it books.
 *
 * An entry is usually one movement. A batch is one booking of many transactions: the bank books
 * the total and lists what it is made of. Where the list adds up to the total each transaction
 * becomes an entry of its own, because that is what a ledger matches against. Where it does not,
 * the total is booked once and whole, since the account moved by the total whatever the list
 * says.
 *
 * @internal
 */
final class CamtEntry
{
    /** The statuses of an entry that is not on the account yet: pending, and for information only. */
    private const array NOT_BOOKED = ['PDNG', 'INFO'];

    /**
     * The entries one `Ntry` books, or nothing for an entry that is not on the account yet.
     *
     * It refuses with the error of the first amount, currency, direction or date that cannot be
     * read, `malformed` for an entry without an amount and `no_date` for one without a day.
     *
     * @return ?list<Entry>
     */
    public static function read(XmlElement $node, CamtContext $context): ?array
    {
        // The status is a bare code, or since version 8 of the message a code inside a `Cd`.
        $stage = $node->stated('Sts', 'Cd') ?? $node->stated('Sts');
        if ($stage !== null && \in_array($stage, self::NOT_BOOKED, true)) {
            return null;
        }
        $line = $context->line($node);
        $amount = $node->child('Amt') ?? throw Refused::malformed($line);
        $indicator = $node->child('CdtDbtInd') ?? throw Refused::badDirection($line);
        $debit = $context->debit($indicator);
        $whole = $context->money($amount)->directed($debit);
        $value = $context->day($node->child('ValDt'));
        $booked = $context->day($node->child('BookgDt')) ?? $value ?? throw Refused::noDate($line);
        $base = new Entry($booked, $whole);
        $base->direction = $debit ? 'debit' : 'credit';
        $base->valueDate = $value;
        $base->bankReference = $node->stated('AcctSvcrRef');
        $base->kind = self::kind($node) ?? $node->stated('BkTxCd', 'Prtry', 'Cd');
        $told = static fn(string ...$names): string => $node->stated(...$names) ?? '';
        $base->note('message_id', $context->message ?? '');
        $base->note('status', $stage ?? '');
        $base->note('entry_reference', $told('NtryRef'));
        $base->note('reversal', $told('RvslInd'));
        $base->note('proprietary_code', $told('BkTxCd', 'Prtry', 'Cd'));
        $base->note('additional_entry_info', $told('AddtlNtryInf'));
        $base->note('batch_message_id', $told('NtryDtls', 'Btch', 'MsgId'));
        $base->note('batch_payment_id', $told('NtryDtls', 'Btch', 'PmtInfId'));

        $details = [];
        foreach ($node->children('NtryDtls') as $group) {
            array_push($details, ...$group->children('TxDtls'));
        }
        if (\count($details) === 1) {
            self::describe($base, $details[0], $debit);
        }
        if (\count($details) < 2) {
            return [$base];
        }
        $found = self::shares($details, $whole, $debit, $context);
        if (
            $found !== null
            && Total::of(Lists::map(static fn(
                #[SensitiveParameter]
                array $share,
            ): int => $share[1]->minor, $found))->is($whole->minor)
        ) {
            return self::split($base, $found, $context);
        }
        $base->note('transactions', (string) \count($details));

        return [$base];
    }

    /** The bank transaction code as `DOMAIN/FAMILY/SUBFAMILY`, as far as the file states it. */
    private static function kind(XmlElement $entry): ?string
    {
        $code = $entry->child('BkTxCd');
        if ($code === null) {
            return null;
        }
        $parts = Lists::filter(
            [
                $code->stated('Domn', 'Cd'),
                $code->stated('Domn', 'Fmly', 'Cd'),
                $code->stated('Domn', 'Fmly', 'SubFmlyCd'),
            ],
            static fn(#[SensitiveParameter] ?string $part): bool => $part !== null,
        );

        return $parts === [] ? null : implode('/', $parts);
    }

    /**
     * The other side of a transaction: the debtor of money that came in and the creditor of money
     * that went out, or the ultimate party of that role where the direct one is not named.
     *
     * The party of the other role is the holder of the account, or stands in for the holder, so
     * it is never taken: a transaction that names nobody on the far side has no counterparty.
     *
     * @return ?array{name: ?string, account: ?string, bic: ?string}
     */
    private static function counterparty(XmlElement $detail, bool $debit): ?array
    {
        $role = $debit ? 'Cdtr' : 'Dbtr';
        // Since version 8 the party sits one element deeper.
        $name = static fn(
            #[SensitiveParameter]
            string $named,
        ): ?string => $detail->stated('RltdPties', $named, 'Nm')
            ?? $detail->stated('RltdPties', $named, 'Pty', 'Nm');
        $account = "{$role}Acct";
        $agent = "{$role}Agt";

        // An account is an IBAN or, for a card scheme or a domestic number, some other identifier.
        // Reading the IBAN alone leaves those without an account.
        return Entry::party(
            $name($role) ?? $name("Ultmt{$role}"),
            $detail->stated('RltdPties', $account, 'Id', 'IBAN')
                ?? $detail->stated('RltdPties', $account, 'Id', 'Othr', 'Id'),
            $detail->stated('RltdAgts', $agent, 'FinInstnId', 'BICFI')
                ?? $detail->stated('RltdAgts', $agent, 'FinInstnId', 'BIC'),
        );
    }

    /** Adds to `entry` what one `TxDtls` states about it. */
    private static function describe(Entry $entry, XmlElement $detail, bool $debit): void
    {
        $told = static fn(string ...$names): string => $detail->stated(...$names) ?? '';
        $entry->endToEndId = Text::reference($detail->stated('Refs', 'EndToEndId'));
        $entry->bankReference ??= $detail->stated('Refs', 'AcctSvcrRef');
        $entry->counterparty = self::counterparty($detail, $debit);
        $remittance = $detail->child('RmtInf');
        $unstructured = $remittance === null
            ? []
            : array_map(static fn(XmlElement $line): string => $line->ownText(), $remittance->children('Ustrd'));
        $entry->remittance = Text::stated(Text::collapse(implode(' ', $unstructured)));
        $entry->note('instruction_id', $told('Refs', 'InstrId'));
        $entry->note('transaction_id', $told('Refs', 'TxId'));
        $entry->note('mandate_id', $told('Refs', 'MndtId'));
        $entry->note('payment_information_id', $told('Refs', 'PmtInfId'));
        $entry->note('structured_reference', $told('RmtInf', 'Strd', 'CdtrRefInf', 'Ref'));
        $entry->note('additional_remittance_info', $told('RmtInf', 'Strd', 'AddtlRmtInf'));
        $entry->note('additional_transaction_info', $told('AddtlTxInf'));
    }

    /**
     * What each transaction of a batch moved the account by, and which way, or nothing when one
     * of them does not say, or says it in another currency than the entry's.
     *
     * @param list<XmlElement> $details
     *
     * @return ?list<array{XmlElement, Money, bool}>
     */
    private static function shares(
        #[SensitiveParameter]
        array $details,
        Money $whole,
        bool $debit,
        CamtContext $context,
    ): ?array {
        $found = [];
        foreach ($details as $detail) {
            $amount = $detail->child('Amt') ?? $detail->path('AmtDtls', 'TxAmt', 'Amt');
            if ($amount === null) {
                return null;
            }
            $indicator = $detail->child('CdtDbtInd');
            $way = $indicator === null ? $debit : $context->debit($indicator);
            $booked = $context->money($amount)->directed($way);
            if ($booked->currency !== $whole->currency) {
                return null;
            }
            $found[] = [$detail, $booked, $way];
        }

        return $found;
    }

    /**
     * The entries of a batch whose transactions add up to its total.
     *
     * @param list<array{XmlElement, Money, bool}> $found
     *
     * @return list<Entry>
     */
    private static function split(Entry $base, #[SensitiveParameter] array $found, CamtContext $context): array
    {
        $entries = [];
        foreach ($found as [$detail, $booked, $debit]) {
            $entry = clone $base;
            $entry->amount = $booked;
            $entry->direction = $debit ? 'debit' : 'credit';
            // The amount the payer instructed is what the transaction was for. Where the file
            // states it, what the account moved by is stated beside it.
            $instructed = $detail->path('AmtDtls', 'InstdAmt', 'Amt');
            if ($instructed !== null) {
                $entry->amount = $context->money($instructed)->directed($debit);
                $entry->settled = $booked;
            }
            self::describe($entry, $detail, $debit);
            $entries[] = $entry;
        }

        return $entries;
    }
}
