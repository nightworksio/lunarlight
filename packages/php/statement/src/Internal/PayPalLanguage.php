<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use SensitiveParameter;

/**
 * The headers and the event names of a PayPal export in one language.
 *
 * @internal
 */
final readonly class PayPalLanguage
{
    /** The column that names the payment a row belongs to, which PayPal writes in English in every language. */
    public const string REFERENCE = 'Reference Txn ID';

    /**
     * @param list<string> $signature the columns whose names tell an export in this language
     * @param list<string> $payments the events that are payments
     * @param list<string> $conversions the events that convert the money of a payment
     * @param list<string> $holds the events that move nothing in the end
     */
    public function __construct(
        #[SensitiveParameter]
        public array $signature,
        #[SensitiveParameter]
        public string $date,
        #[SensitiveParameter]
        public string $event,
        #[SensitiveParameter]
        public string $currency,
        #[SensitiveParameter]
        public string $gross,
        #[SensitiveParameter]
        public string $fee,
        #[SensitiveParameter]
        public string $net,
        #[SensitiveParameter]
        public string $id,
        public string $name,
        #[SensitiveParameter]
        public string $account,
        #[SensitiveParameter]
        public array $payments,
        #[SensitiveParameter]
        public array $conversions,
        #[SensitiveParameter]
        public array $holds,
    ) {}

    public static function dutch(): self
    {
        return new self(
            ['Datum', 'Tijd', 'Tijdzone', 'Omschrijving', 'Valuta', 'Bruto', 'Transactiereferentie', self::REFERENCE],
            'Datum',
            'Omschrijving',
            'Valuta',
            'Bruto',
            'Kosten',
            'Netto',
            'Transactiereferentie',
            'Naam',
            'Bankrekening',
            [
                'Vooraf goedgekeurde betaling – rekening betaald door gebruiker',
                'Express Checkout-betaling',
                'Kosten',
                'Bankstorting naar PP-rekening',
                'Algemene kaartstorting',
                'Bankstorting',
                'General Withdrawal',
                'Transfer to bank',
            ],
            ['Algemene valutaomrekening'],
            ['Hold', 'Authorization', 'Reserve', 'Reversal of General Account Hold'],
        );
    }

    /**
     * The language of an export with `headers`, where there is a profile of it.
     *
     * @param list<string> $headers
     */
    public static function of(#[SensitiveParameter] array $headers): ?self
    {
        $dutch = self::dutch();

        return array_all(
            $dutch->signature,
            static fn(string $name): bool => \in_array($name, $headers, true),
        ) ? $dutch : null;
    }
}
