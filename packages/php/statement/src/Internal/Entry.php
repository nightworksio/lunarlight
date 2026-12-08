<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use SensitiveParameter;

/**
 * One movement of the account, as a reader builds it. A reader adds nothing the file did not
 * state: a field a format has no place for is nothing, never a guess, and what a format states
 * that the model has no field for is kept by name in `raw`.
 *
 * @internal
 */
final class Entry
{
    public ?string $valueDate = null;

    /** `credit` or `debit`, stated apart from the amount's sign, because an amount of zero has none. */
    public string $direction;

    /** What the account moved by, where it differs from the amount. */
    public ?Money $settled = null;

    /** @var ?array{name: ?string, account: ?string, bic: ?string} */
    public ?array $counterparty = null;

    public ?string $remittance = null;

    public ?string $endToEndId = null;

    public ?string $bankReference = null;

    public ?string $kind = null;

    /** @var array<string, string> the fields the file states that have no place above, by their name in the file */
    public array $raw = [];

    /** An entry booked on `booked` for `amount`, its direction the amount's sign. */
    public function __construct(#[SensitiveParameter] public string $booked, public Money $amount)
    {
        $this->direction = $amount->minor < 0 ? 'debit' : 'credit';
    }

    /**
     * A counterparty, or nothing where it names nothing.
     *
     * @return ?array{name: ?string, account: ?string, bic: ?string}
     */
    public static function party(
        #[SensitiveParameter]
        ?string $name,
        #[SensitiveParameter]
        ?string $account,
        #[SensitiveParameter]
        ?string $bic,
    ): ?array {
        return $name === null && $account === null && $bic === null
            ? null
            : ['name' => $name, 'account' => $account, 'bic' => $bic];
    }

    /** Keeps `value` in `raw` under `name`, trimmed, where it holds anything. */
    public function note(string $name, #[SensitiveParameter] string $value): void
    {
        $trimmed = Text::trim($value);
        if ($trimmed !== '') {
            $this->raw[$name] = $trimmed;
        }
    }

    /** What the entry moved the account by: what it settled where it says, and otherwise its amount. */
    public function moved(): Money
    {
        return $this->settled ?? $this->amount;
    }

    /**
     * The entry as it is answered: its `raw` an object whose keys are in the order of their
     * bytes, as the Rust crate writes it; written for JSON, an object even where it is empty.
     *
     * @return array<string, mixed>
     */
    public function written(bool $json = false): array
    {
        $raw = $this->raw;
        ksort($raw, SORT_STRING);

        return [
            'booked' => $this->booked,
            'value_date' => $this->valueDate,
            'amount' => $this->amount->written(),
            'direction' => $this->direction,
            'settled' => $this->settled?->written(),
            'counterparty' => $this->counterparty,
            'remittance' => $this->remittance,
            'end_to_end_id' => $this->endToEndId,
            'bank_reference' => $this->bankReference,
            'kind' => $this->kind,
            'raw' => $json ? (object) $raw : $raw,
        ];
    }
}
