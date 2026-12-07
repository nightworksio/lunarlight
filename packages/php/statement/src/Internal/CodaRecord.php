<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use SensitiveParameter;

/**
 * A record of a CODA file, a character at a time, and its line. Every place is counted from one,
 * as the standard's annex counts it.
 *
 * @internal
 */
final readonly class CodaRecord
{
    /** @param list<string> $characters */
    public function __construct(#[SensitiveParameter] public array $characters, public int $line) {}

    /** The characters from place `from` to place `to`, both counted from one. */
    public function field(int $from, int $to): string
    {
        return implode('', \array_slice($this->characters, $from - 1, $to - $from + 1));
    }

    public function told(int $from, int $to): ?string
    {
        return Text::stated($this->field($from, $to));
    }

    /** What is there, where it is a number that is not all zeros. */
    public function numbered(int $from, int $to): ?string
    {
        $told = $this->told($from, $to);

        return $told !== null && trim($told, '0') !== '' ? $told : null;
    }

    public function figure(int $from, #[SensitiveParameter] string $currency): Money
    {
        return Flaw::sure(Amount::thousandths($this->field($from, $from + 14), $currency), $this->line);
    }

    /** The amount at `from`, with its sign in the place before it. */
    public function amount(int $from, #[SensitiveParameter] string $currency): Money
    {
        $sign = $this->field($from - 1, $from - 1);
        if ($sign !== '0' && $sign !== '1') {
            throw Refused::badDirection($this->line);
        }

        return $this->figure($from, $currency)->directed($sign === '1');
    }

    /** The day at `from`, or nothing where it is zeros. */
    public function day(int $from, int $around): ?string
    {
        $written = $this->field($from, $from + 5);

        return $written === '000000' ? null : Flaw::sure(Day::coda($written, $around), $this->line);
    }
}
