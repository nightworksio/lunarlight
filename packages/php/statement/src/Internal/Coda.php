<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use SensitiveParameter;

/**
 * Reading CODA, the coded statement of account of Belgian banks, as Febelfin's standard has it in
 * its versions 2.6 and 2.7. Every place below is counted from one, as the standard's annex counts
 * it.
 *
 * A file is records of 128 characters. The first character says what a record is: `0` heads a
 * statement, `1` states the account and the old balance, `2` is a movement in up to three parts,
 * `3` adds information to a movement, `8` states the new balance, `4` is a free communication and
 * `9` is the trailer, which counts the records `1`, `2`, `3` and `8` of its statement and sums the
 * amounts of the movements with detail number `0000`. A statement that disagrees with its own
 * trailer, or has none, is refused: it was cut or changed on the way.
 *
 * An entry's `raw` holds `sequence` and `detail`, `statement_sequence`, `globalisation`,
 * `structured_type` and `structured_communication`, `r_transaction`, `reason`,
 * `category_purpose`, `purpose`, `counterparty_currency`, `information` and `details`.
 *
 * @internal
 */
final class Coda
{
    private const int WIDTH = 128;

    private const string MAIN = '0000';

    /** The release of the CODA format this reader reads, which its header names in its last place. */
    private const string RELEASE = '2';

    /** Whether the header of a statement was read, and the reference it names. */
    private bool $headed = false;

    private ?string $reference = null;

    /** The statement under way, if any, and what is known of it. */
    private ?Open $open = null;

    private string $structure = '';

    private string $number = '';

    private string $currency = '';

    /** @var list<CodaGroup> */
    private array $groups = [];

    private int $records = 0;

    private Total $debit;

    private Total $credit;

    /** @var list<Open> */
    private array $done = [];

    private int $entries = 0;

    private function __construct(private readonly Ceilings $ceilings, private readonly int $year)
    {
        [$this->debit, $this->credit] = [new Total(), new Total()];
    }

    /** Whether `line` heads a CODA file of the version this reader reads. */
    public static function heads(#[SensitiveParameter] string $line): bool
    {
        return str_starts_with($line, '0') && str_ends_with($line, self::RELEASE)
            && \count(Text::characters($line)) === self::WIDTH;
    }

    /**
     * Every statement of the CODA file `bytes`.
     *
     * @return list<Open>
     */
    public static function read(#[SensitiveParameter] string $bytes, Ceilings $ceilings, int $year): array
    {
        $ceilings->admit($bytes);
        $reading = new self($ceilings, $year);
        $lastLine = null;
        foreach (Text::lines(Text::decode($bytes)) as $index => $line) {
            $number = $index + 1;
            $ceilings->admitLine($number, $line);
            if (Text::trim($line) === '') {
                continue;
            }
            if ($lastLine === null && !self::heads($line)) {
                throw Refused::notThisFormat();
            }
            $lastLine = $number;
            $record = new CodaRecord(Text::characters($line), $number);
            if (\count($record->characters) !== self::WIDTH) {
                throw Refused::malformed($number);
            }
            $reading->record($record);
        }
        if ($lastLine === null) {
            throw Refused::notThisFormat();
        }
        // Every statement ends in its trailer, so one that is still open here was cut short.
        if ($reading->headed || $reading->open !== null) {
            throw Refused::malformed($lastLine);
        }

        return $reading->done;
    }

    /**
     * The account number and currency of an account zone, as the structure of the account lays
     * it out.
     *
     * @return ?array{?string, ?string}
     */
    private static function account(#[SensitiveParameter] string $zone, #[SensitiveParameter] string $structure): ?array
    {
        $glyphs = Text::characters($zone);
        $cut = static fn(int $from, int $to): ?string => Text::stated(
            implode('', \array_slice($glyphs, $from, $to - $from)),
        );

        return match ($structure) {
            // A Belgian number of twelve digits, and its currency after a blank.
            '0' => [$cut(0, 12), $cut(13, 16)],
            // A foreign number, or the IBAN of a foreign account.
            '1', '3' => [$cut(0, 34), $cut(34, 37)],
            // The IBAN of a Belgian account is thirty-one characters wide.
            '2' => [$cut(0, 31), $cut(34, 37)],
            default => null,
        };
    }

    /**
     * The counterparty's account and its currency, in the layout of the payment it came from.
     *
     * @return array{?string, ?string}
     */
    private static function otherAccount(#[SensitiveParameter] string $zone): array
    {
        $glyphs = Text::characters($zone);
        $blank = array_search(' ', $glyphs, true);
        $number = \array_slice($glyphs, 0, $blank === false ? null : $blank);
        $cut = static fn(int $from): ?string => Text::stated(implode('', \array_slice($glyphs, $from, 3)));
        $domestic = \count($number) === 12 ? $cut(13) : null;

        return [Text::stated(implode('', $number)), $cut(34) ?? $domestic];
    }

    private function current(int $line): Open
    {
        $open = $this->open ?? throw Refused::noAccount($line);
        ++$this->records;

        return $open;
    }

    private function last(CodaRecord $record): CodaMovement
    {
        $this->current($record->line);
        $group = $this->groups === [] ? null : $this->groups[\count($this->groups) - 1];
        $movement = $group?->last();
        if ($movement !== null && $movement->numbers === $record->field(3, 10)) {
            return $movement;
        }

        throw Refused::malformed($record->line);
    }

    private function header(CodaRecord $record): void
    {
        if ($this->headed || $this->open !== null || $record->characters[self::WIDTH - 1] !== self::RELEASE) {
            throw Refused::malformed($record->line);
        }
        $this->headed = true;
        $this->reference = $record->told(25, 34);
    }

    private function oldBalance(CodaRecord $record): void
    {
        $line = $record->line;
        if (!$this->headed) {
            throw Refused::malformed($line);
        }
        $this->headed = false;
        $structure = $record->field(2, 2);
        [$number, $code] = self::account($record->field(6, 42), $structure) ?? throw Refused::malformed($line);
        if ($number === null) {
            throw Refused::noAccount($line);
        }
        $currency = ($code === null ? null : Money::currency($code)) ?? throw Refused::badCurrency($line);
        $amount = $record->amount(44, $currency);
        $date = $record->day(59, $this->year) ?? throw Refused::noDate($line);
        $opened = new Open();
        $opened->account = ['number' => $number, 'currency' => $currency];
        $opened->id = $this->reference;
        // The number of the coded statement goes up with every file. A bank that keeps none there
        // may still number its paper statement.
        $opened->sequence = $record->numbered(126, 128) ?? $record->numbered(3, 5);
        $opened->opening = new Balance($amount, $date);
        $this->open = $opened;
        [
            $this->structure,
            $this->number,
            $this->currency,
            $this->groups,
            $this->records,
        ] = [$structure, $number, $currency, [], 1];
        [$this->debit, $this->credit] = [new Total(), new Total()];
    }

    private function movement(CodaRecord $record): void
    {
        $line = $record->line;
        ++$this->entries;
        $this->ceilings->admitEntries($this->entries);
        $this->current($line);
        $amount = $record->amount(33, $this->currency);
        $value = $record->day(48, $this->year);
        $booked = $record->day(116, $this->year) ?? $value ?? throw Refused::noDate($line);
        $made = new Entry($booked, $amount);
        $debit = $record->field(32, 32) === '1';
        if ($debit) {
            $made->direction = 'debit';
        }
        $made->valueDate = $value;
        $made->bankReference = $record->told(11, 31);
        $made->kind = $record->told(54, 61);
        [$sequence, $detail] = [$record->field(3, 6), $record->field(7, 10)];
        $made->note('sequence', $sequence);
        $made->note('detail', $detail);
        $made->note('statement_sequence', $record->field(122, 124));
        $made->note('globalisation', $record->field(125, 125));
        $movement = new CodaMovement(
            $made,
            $record->field(3, 10),
            $record->characters[53],
            $record->field(62, 62) === '1',
            $record->field(63, 115),
        );
        if ($detail === self::MAIN) {
            if ($debit) {
                $this->debit->add(-$amount->minor);
            } else {
                $this->credit->add($amount->minor);
            }
            $this->groups[] = new CodaGroup($movement);

            return;
        }
        // A detail belongs to the record `0000` of its own sequence number, which comes before it.
        $group = $this->groups === [] ? null : $this->groups[\count($this->groups) - 1];
        if ($group === null || !str_starts_with($group->total->numbers, $sequence)) {
            throw Refused::malformed($line);
        }
        $group->parts[] = $movement;
    }

    private function more(CodaRecord $record, #[SensitiveParameter] string $article): void
    {
        $movement = $this->last($record);
        $made = $movement->entry;
        $known = $made->counterparty;
        [$name, $number, $bic] = [$known['name'] ?? null, $known['account'] ?? null, $known['bic'] ?? null];
        if ($article === '2') {
            $movement->communication .= $record->field(11, 63);
            $made->endToEndId = Text::reference($record->told(64, 98));
            $bic = $record->told(99, 109);
            $made->note('r_transaction', $record->field(113, 113));
            $made->note('reason', $record->field(114, 117));
            $made->note('category_purpose', $record->field(118, 121));
            $made->note('purpose', $record->field(122, 125));
        } else {
            [$number, $currency] = self::otherAccount($record->field(11, 47));
            $name = $record->told(48, 82);
            $made->note('counterparty_currency', $currency ?? '');
            $movement->communication .= $record->field(83, 125);
        }
        $made->counterparty = Entry::party($name, $number, $bic);
    }

    private function information(CodaRecord $record, #[SensitiveParameter] string $article): void
    {
        $text = match ($article) {
            '1' => $record->field(41, 113),
            '2' => $record->field(11, 115),
            default => $record->field(11, 100),
        };
        $this->last($record)->information .= $text;
    }

    private function newBalance(CodaRecord $record): void
    {
        $line = $record->line;
        $open = $this->current($line);
        $named = self::account($record->field(5, 41), $this->structure);
        if ($named === null || $named[0] !== $this->number) {
            throw Refused::malformed($line);
        }
        $amount = $record->amount(43, $this->currency);
        $date = $record->day(58, $this->year) ?? throw Refused::noDate($line);
        $open->closing = new Balance($amount, $date);
    }

    private function trailer(CodaRecord $record): void
    {
        $line = $record->line;
        $open = $this->open ?? throw Refused::noAccount($line);
        $this->open = null;
        $count = $record->field(17, 22);
        if (preg_match('/^[0-9]+$/D', $count) !== 1) {
            throw Refused::malformed($line);
        }
        $debit = $record->figure(23, $this->currency)->minor;
        $credit = $record->figure(38, $this->currency)->minor;
        if ((int) $count !== $this->records || !$this->debit->is($debit) || !$this->credit->is($credit)) {
            throw Refused::badTotal($line);
        }
        $open->entries = array_merge(
            ...array_map(static fn(CodaGroup $group): array => $group->entries(), $this->groups),
        );
        $open->spanned();
        $this->done[] = $open;
    }

    private function record(CodaRecord $record): void
    {
        [$kind, $article] = [$record->characters[0], $record->characters[1]];
        switch ($kind) {
            case '0':
                $this->header($record);

                return;
            case '1':
                $this->oldBalance($record);

                return;
            case '2':
                if ($article === '1') {
                    $this->movement($record);

                    return;
                }
                if ($article === '2' || $article === '3') {
                    $this->more($record, $article);

                    return;
                }
                break;
            case '3':
                if (\in_array($article, ['1', '2', '3'], true)) {
                    $this->information($record, $article);

                    return;
                }
                break;
            case '8':
                $this->newBalance($record);

                return;
            case '9':
                $this->trailer($record);

                return;
                // A free communication says nothing about a movement, and the trailer does not
                // count it.
            case '4':
                return;
        }

        throw Refused::malformed($record->line);
    }
}
