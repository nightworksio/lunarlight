<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use SensitiveParameter;

/**
 * An amount in whole minor units of its currency, never a float.
 *
 * @internal
 */
final readonly class Money
{
    /**
     * The most minor units an amount holds either side of zero: fifteen digits, which a double
     * holds exactly in every language, and more than any statement's balance.
     */
    public const int MOST_MINOR = 999_999_999_999_999;

    private function __construct(public int $minor, #[SensitiveParameter] public string $currency) {}

    /** `minor` units of `currency`, or nothing where it is past {@see self::MOST_MINOR}. */
    public static function of(int $minor, #[SensitiveParameter] string $currency): ?self
    {
        return abs($minor) > self::MOST_MINOR ? null : new self($minor, $currency);
    }

    /** The currency `code` names in capitals, where it is three ASCII letters. */
    public static function currency(string $code): ?string
    {
        return preg_match('/^[A-Za-z]{3}$/D', $code) === 1 ? strtoupper($code) : null;
    }

    /** How many decimals the amounts of `currency` have, as ISO 4217 says. */
    public static function exponent(#[SensitiveParameter] string $currency): int
    {
        return match ($currency) {
            'BIF', 'CLP', 'DJF', 'GNF', 'ISK', 'JPY', 'KMF', 'KRW', 'PYG', 'RWF', 'UGX', 'UYI', 'VND', 'VUV',
            'XAF', 'XOF', 'XPF' => 0,
            'BHD', 'IQD', 'JOD', 'KWD', 'LYD', 'OMR', 'TND' => 3,
            'CLF', 'UYW' => 4,
            default => 2,
        };
    }

    /** The amount turned the other way. */
    public function negated(): self
    {
        return new self(-$this->minor, $this->currency);
    }

    /** The amount with the sign of a debit or of a credit, whatever it had. */
    public function directed(bool $debit): self
    {
        $magnitude = abs($this->minor);

        return new self($debit ? -$magnitude : $magnitude, $this->currency);
    }

    /** @return array{minor: int, currency: string} */
    public function written(): array
    {
        return ['minor' => $this->minor, 'currency' => $this->currency];
    }
}
