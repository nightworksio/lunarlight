<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use SensitiveParameter;

/**
 * Reading MT940, the SWIFT customer statement message.
 *
 * A file is a run of tagged fields. `:20:` opens a statement, `:25:` names its account, `:60F:`
 * states the opening balance and its currency, each `:61:` is an entry with its narrative in the
 * `:86:` that follows, and `:62F:` closes the statement on its final balance. A statement too long
 * for one message continues on the next: that page repeats `:20:` and `:25:`, reopens on `:60M:`
 * and the page before it ends on `:62M:`.
 *
 * An entry's `raw` holds `status`, `customer_reference`, `supplementary`, `narrative` (field 86 as
 * written), `gvc` (its business transaction code), and each SEPA keyword or code word of field 86
 * under its own name.
 *
 * @internal
 */
final class Mt940
{
    /** @var list<Open> */
    private array $done = [];

    /** The statement under way, if any. */
    private ?Open $open = null;

    /** The currency of the statement under way, where its opening balance states one. */
    private ?string $currency = null;

    /** Whether the statement under way was closed on its final balance. */
    private bool $closed = false;

    private bool $closingUnreadable = false;

    private ?string $id = null;

    private ?Mt940Line $pending = null;

    private int $entries = 0;

    private function __construct(private readonly Ceilings $ceilings, private readonly int $year) {}

    /**
     * Every statement of the MT940 file `bytes`.
     *
     * @return list<Open>
     */
    public static function read(#[SensitiveParameter] string $bytes, Ceilings $ceilings, int $year): array
    {
        $ceilings->admit($bytes);
        $found = Mt940Field::all(Text::decode($bytes), $ceilings);
        if (!array_any($found, static fn(Mt940Field $field): bool => $field->tag === '20')) {
            throw Refused::notThisFormat();
        }
        $reading = new self($ceilings, $year);
        foreach ($found as $field) {
            $reading->field($field);
        }
        $reading->file(null);
        $reading->close();

        return $reading->done;
    }

    /** The balance field 60 or 62 writes: `C` or `D`, `YYMMDD`, the currency and the amount. */
    private static function balance(#[SensitiveParameter] string $content, int $around): ?Balance
    {
        $written = Text::trim($content);
        $sign = substr($written, 0, 1);
        $code = substr($written, 7, 3);
        if (\strlen($written) < 10 || ($sign !== 'C' && $sign !== 'D') || preg_match('/^[A-Z]{3}$/D', $code) !== 1) {
            return null;
        }
        $read = Flaw::ok(Amount::swift(substr($written, 10), $code));
        $on = Flaw::ok(Day::swift(substr($written, 1, 6), $around));
        if ($read === null || $on === null) {
            return null;
        }

        return new Balance($sign === 'D' ? $read->negated() : $read, $on);
    }

    private function close(): void
    {
        $open = $this->open;
        if ($open !== null) {
            if ($this->closingUnreadable) {
                $open->remarks[] = 'closing_unreadable';
            }
            $open->spanned();
            $this->done[] = $open;
        }
        $this->open = null;
    }

    private function begin(): Open
    {
        $this->close();
        $open = new Open();
        $open->id = $this->id;
        [$this->open, $this->currency, $this->closed, $this->closingUnreadable] = [$open, null, false, false];

        return $open;
    }

    private function current(): Open
    {
        return $this->open !== null && !$this->closed ? $this->open : $this->begin();
    }

    private function identify(#[SensitiveParameter] string $content): void
    {
        $this->id = Text::stated($content);
        if ($this->open === null || $this->closed) {
            $this->begin();
        }
    }

    private function nameAccount(#[SensitiveParameter] string $content): void
    {
        $number = Text::trim($content);
        $known = $this->current()->account;
        $open = $known !== null && $known['number'] !== $number ? $this->begin() : $this->current();
        $open->account = ['number' => $number, 'currency' => null];
    }

    private function openOn(#[SensitiveParameter] string $content, bool $firstPage): void
    {
        $read = self::balance($content, $this->year);
        $open = $this->current();
        if ($read !== null) {
            $this->currency = $read->amount->currency;
            $open->opening ??= $read;
        } elseif ($firstPage) {
            $this->currency = null;
        }
    }

    private function closeOn(#[SensitiveParameter] string $content, bool $lastPage): void
    {
        $read = self::balance($content, $this->year);
        $open = $this->current();
        $open->closing = $read;
        $this->closingUnreadable = $read === null;
        $this->closed = $lastPage;
    }

    private function enter(Mt940Field $field): void
    {
        $line = $field->line;
        ++$this->entries;
        $this->ceilings->admitEntries($this->entries);
        $open = $this->current();
        if ($open->account === null) {
            throw Refused::noAccount($line);
        }
        $currency = $this->currency ?? throw Refused::noCurrency($line);
        $parsed = Mt940Line::parse($field->content, $currency, $this->year);
        if ($parsed === Mt940Line::SHAPE) {
            throw Refused::malformed($line);
        }
        if ($parsed instanceof Flaw) {
            throw $parsed->at($line);
        }
        $this->pending = $parsed instanceof Mt940Line ? $parsed : null;
    }

    private function file(#[SensitiveParameter] ?string $narrative): void
    {
        $line = $this->pending;
        $this->pending = null;
        if ($line === null || $this->open === null) {
            return;
        }
        $told = $narrative === null ? new Narrative() : Narrative::parse($narrative);
        $this->open->entries[] = self::booked($line, $told, $narrative);
    }

    private function field(Mt940Field $field): void
    {
        if ($field->tag === '86') {
            $this->file($field->content);

            return;
        }
        // Any other field ends the entry before it: a narrative further on belongs to something
        // else.
        $this->file(null);
        switch ($field->tag) {
            case '20':
                $this->identify($field->content);
                break;
            case '25':
                $this->nameAccount($field->content);
                break;
            case '28C':
                $this->current()->sequence ??= Text::stated($field->content);
                break;
            case '60F':
            case '60M':
                $this->openOn($field->content, $field->tag === '60F');
                break;
            case '62M':
            case '62F':
                $this->closeOn($field->content, $field->tag === '62F');
                break;
            case '61':
                $this->enter($field);
                break;
                // Banks add fields of their own, and a file is not refused for one this reader has
                // no use for.
        }
    }

    /** The entry of `line` and the narrative `told` of it, which is `narrative` as written. */
    private static function booked(Mt940Line $line, Narrative $told, #[SensitiveParameter] ?string $narrative): Entry
    {
        // SWIFT writes the value date first and the entry date second, and an entry belongs to the
        // day the bank booked it. Where the line states no entry date, the two are one.
        $made = new Entry($line->entry ?? $line->value, $line->amount);
        $made->valueDate = $line->value;
        $made->counterparty = Entry::party($told->name, $told->account, $told->keyword('BIC'));
        $made->remittance = $told->description;
        $customer = $told->coded ? null : $line->customer;
        $made->endToEndId = Text::reference($told->keyword('EREF')) ?? Text::reference($customer);
        $made->bankReference = $line->bank;
        $made->kind = $line->kind;
        $made->note('status', $line->status);
        $made->note('customer_reference', $line->customer ?? '');
        $made->note('supplementary', $line->supplementary ?? '');
        $made->note('narrative', $narrative ?? '');
        $made->note('gvc', $told->code ?? '');
        foreach ($told->keywords as [$name, $value]) {
            $made->note($name, $value);
        }

        return $made;
    }
}
