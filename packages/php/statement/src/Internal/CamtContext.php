<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use SensitiveParameter;

/**
 * What every entry of one CAMT message shares: the document, for the line an element stands on,
 * and the message's own identifier, from its group header.
 *
 * @internal
 */
final readonly class CamtContext
{
    public function __construct(
        #[SensitiveParameter]
        public string $text,
        #[SensitiveParameter]
        public ?string $message,
    ) {}

    /** The line `node` opens on. */
    public function line(XmlElement $node): int
    {
        return Text::lineOf($this->text, $node->start);
    }

    /** The amount an `Amt` element states, unsigned: its text in the currency of its `Ccy`. */
    public function money(XmlElement $amount): Money
    {
        $line = $this->line($amount);
        $code = null;
        foreach ($amount->attributes as $attribute) {
            if ($attribute->local === 'Ccy') {
                $code = Money::currency($attribute->value);
                break;
            }
        }

        return Flaw::sure(Amount::xml($amount->ownText(), $code ?? throw Refused::badCurrency($line)), $line);
    }

    /** Whether a `CdtDbtInd` element says money left the account. */
    public function debit(XmlElement $indicator): bool
    {
        return match (Text::trim($indicator->ownText())) {
            'CRDT' => false,
            'DBIT' => true,
            default => throw Refused::badDirection($this->line($indicator)),
        };
    }

    /** The day a date element states, in its `Dt` or its `DtTm`. */
    public function day(?XmlElement $holder): ?string
    {
        if ($holder === null) {
            return null;
        }
        $written = $holder->stated('Dt') ?? $holder->stated('DtTm');

        return $written === null ? null : Flaw::sure(Day::iso($written), $this->line($holder));
    }
}
