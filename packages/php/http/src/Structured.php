<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use SensitiveParameter;

/**
 * A structured field's dictionary (RFC 9651), read as the Rust crate `lunarlight-http` reads one:
 * the same members, the same refusals, at the same byte.
 *
 * A text that is not wholly in the grammar is refused whole, as RFC 9651 asks: the field is then
 * ignored, never half-read. Reading takes time linear in the text, and a key written again takes
 * the place of the value it had, which a PHP array keeps where it first stood.
 */
final class Structured
{
    /** The most digits of an integer. */
    private const int INTEGER_DIGITS = 15;

    /** The most digits of a decimal before its point. */
    private const int WHOLE_DIGITS = 12;

    /** The most digits of a decimal after its point. */
    private const int FRACTION_DIGITS = 3;

    private const string DIGITS = '0123456789';
    private const string KEY = 'abcdefghijklmnopqrstuvwxyz0123456789_-.*';
    private const string TOKEN = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789!#$%&'*+-.^_`|~:/";
    private const string BASE64 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/=';

    private int $at;
    private readonly int $end;

    /** A field without the spaces around it, which RFC 9651 reads past; tabs are not passed over. */
    private function __construct(
        #[SensitiveParameter]
        private readonly string $text,
    ) {
        $this->at = \strlen($text) - \strlen(ltrim($text, ' '));
        $this->end = max($this->at, \strlen(rtrim($text, ' ')));
    }

    /**
     * The field `text` as a dictionary (RFC 9651, section 4.2.2), each member an {@see Item} or an
     * {@see InnerList} by its key. A key written again replaces the value it had where it first
     * stood. A key alone is the boolean `true`, with the parameters written after it.
     *
     * @return array<string, Item|InnerList>
     *
     * @throws StructuredError where the text is no dictionary
     */
    public static function dictionary(#[SensitiveParameter] string $text): array
    {
        $reader = new self($text);
        $members = [];
        while (!$reader->done()) {
            $key = $reader->key();
            $members[$key] = $reader->eat('=')
                ? $reader->member()
                : new Item(new Bare('boolean', true), $reader->parameters());
            if ($reader->listEnds()) {
                break;
            }
        }

        return $members;
    }

    private function malformed(): StructuredError
    {
        return new StructuredError($this->at);
    }

    private function done(): bool
    {
        return $this->at >= $this->end;
    }

    private function peek(): string
    {
        return $this->done() ? '' : $this->text[$this->at];
    }

    private function eat(string $byte): bool
    {
        $found = $this->peek() === $byte;
        $this->at += $found ? 1 : 0;

        return $found;
    }

    /** The next byte, taken. */
    private function take(): string
    {
        $byte = $this->peek();
        if ($byte === '') {
            throw $this->malformed();
        }
        ++$this->at;

        return $byte;
    }

    /** The run of bytes of `allowed` here, taken. */
    private function run(#[SensitiveParameter] string $allowed): string
    {
        $length = min(strspn($this->text, $allowed, $this->at), $this->end - $this->at);
        $run = substr($this->text, $this->at, $length);
        $this->at += $length;

        return $run;
    }

    /**
     * Past the comma between two members, with the space around it. Whether the text ended
     * instead; a comma with nothing after it is refused.
     */
    private function listEnds(): bool
    {
        $this->run(" \t");
        if ($this->done()) {
            return true;
        }
        if (!$this->eat(',')) {
            throw $this->malformed();
        }
        $this->run(" \t");
        if ($this->done()) {
            throw $this->malformed();
        }

        return false;
    }

    /** An item or an inner list. */
    private function member(): Item|InnerList
    {
        return $this->eat('(') ? $this->innerList() : $this->item();
    }

    /** An inner list, after its `(`. */
    private function innerList(): InnerList
    {
        $items = [];
        while (true) {
            $this->run(' ');
            if ($this->eat(')')) {
                return new InnerList($items, $this->parameters());
            }
            $items[] = $this->item();
            if (!\in_array($this->peek(), [' ', ')'], true)) {
                throw $this->malformed();
            }
        }
    }

    private function item(): Item
    {
        return new Item($this->bare(), $this->parameters());
    }

    /**
     * Parameters, each after a `;`. A key written again replaces the value it had where it first
     * stood.
     *
     * @return array<string, Bare>
     */
    private function parameters(): array
    {
        $parameters = [];
        while ($this->eat(';')) {
            $this->run(' ');
            $key = $this->key();
            $parameters[$key] = $this->eat('=') ? $this->bare() : new Bare('boolean', true);
        }

        return $parameters;
    }

    private function key(): string
    {
        $first = $this->peek();
        if ($first === '' || ($first !== '*' && ($first < 'a' || $first > 'z'))) {
            throw $this->malformed();
        }

        return $this->run(self::KEY);
    }

    private function bare(): Bare
    {
        $byte = $this->peek();
        if ($byte === '-' || ($byte !== '' && ctype_digit($byte))) {
            return $this->number();
        }
        if ($byte === '*' || ($byte !== '' && ctype_alpha($byte))) {
            ++$this->at;

            return new Bare('token', $byte . $this->run(self::TOKEN));
        }

        return match ($byte) {
            '"' => new Bare('string', $this->string()),
            ':' => $this->bytes(),
            '?' => $this->boolean(),
            '@' => $this->date(),
            '%' => $this->display(),
            default => throw $this->malformed(),
        };
    }

    /** An integer or a decimal. */
    private function number(): Bare
    {
        $sign = $this->eat('-') ? -1 : 1;
        $first = $this->peek();
        if ($first === '' || !ctype_digit($first)) {
            throw $this->malformed();
        }
        $whole = $this->run(self::DIGITS);
        if (!$this->eat('.')) {
            if (\strlen($whole) > self::INTEGER_DIGITS) {
                throw $this->malformed();
            }

            return new Bare('integer', $sign * self::digits($whole));
        }
        if (\strlen($whole) > self::WHOLE_DIGITS) {
            throw $this->malformed();
        }
        $fraction = $this->run(self::DIGITS);
        if ($fraction === '' || \strlen($fraction) > self::FRACTION_DIGITS) {
            throw $this->malformed();
        }
        $thousandths = self::digits($whole) * 1000 + self::digits(str_pad($fraction, self::FRACTION_DIGITS, '0'));

        return new Bare('decimal', $sign * $thousandths);
    }

    /** A string, from its opening quote. */
    private function string(): string
    {
        ++$this->at;
        $text = '';
        while (true) {
            $byte = $this->take();
            if ($byte === '"') {
                return $text;
            }
            if ($byte === '\\') {
                $byte = $this->take();
                if ($byte !== '"' && $byte !== '\\') {
                    throw $this->malformed();
                }
            } elseif ($byte < ' ' || $byte > '~') {
                throw $this->malformed();
            }
            $text .= $byte;
        }
    }

    /** A byte sequence, from its opening colon. */
    private function bytes(): Bare
    {
        ++$this->at;
        $written = $this->run(self::BASE64);
        if (!$this->eat(':')) {
            throw $this->malformed();
        }
        $bytes = self::lenient($written);
        if ($bytes === null) {
            throw $this->malformed();
        }

        return new Bare('bytes', $bytes);
    }

    private function boolean(): Bare
    {
        ++$this->at;
        $byte = $this->take();
        if ($byte !== '0' && $byte !== '1') {
            throw $this->malformed();
        }

        return new Bare('boolean', $byte === '1');
    }

    /** A date, from its `@`: an integer, and never a decimal. */
    private function date(): Bare
    {
        ++$this->at;
        $number = $this->number();
        if ($number->kind !== 'integer') {
            throw $this->malformed();
        }

        return new Bare('date', $number->value);
    }

    /**
     * A display string, from its `%`: printable ASCII, and each other byte of its UTF-8 as `%` and
     * two lower-case hex digits. RFC 9651 refuses upper case, so a display string has one spelling.
     */
    private function display(): Bare
    {
        ++$this->at;
        if (!$this->eat('"')) {
            throw $this->malformed();
        }
        $bytes = '';
        while (true) {
            $byte = $this->take();
            if ($byte === '"') {
                if (preg_match('//u', $bytes) !== 1) {
                    throw $this->malformed();
                }

                return new Bare('display', $bytes);
            }
            if ($byte === '%') {
                $high = $this->peek();
                $this->at = min($this->at + 1, $this->end);
                $low = $this->peek();
                $this->at = min($this->at + 1, $this->end);
                if (\strlen($high . $low) !== 2 || strspn($high . $low, '0123456789abcdef') !== 2) {
                    throw $this->malformed();
                }
                $bytes .= \chr((int) hexdec($high . $low));
            } elseif ($byte < ' ' || $byte > '~') {
                throw $this->malformed();
            } else {
                $bytes .= $byte;
            }
        }
    }

    /** The number the decimal digits `digits` write. */
    private static function digits(#[SensitiveParameter] string $digits): int
    {
        return (int) $digits;
    }

    /**
     * The bytes the base64 `written` holds, as RFC 9651 asks a reader to take them: padded or not,
     * and with bits after the last byte that are not zero, since writers differ on both and the
     * bytes are the same. Padding stands only at the end of the last group, after two symbols at
     * least.
     */
    private static function lenient(#[SensitiveParameter] string $written): ?string
    {
        $remainder = \strlen($written) % 4;
        $cut = $remainder === 0 ? max(\strlen($written) - 4, 0) : \strlen($written) - $remainder;
        $head = substr($written, 0, $cut);
        $last = rtrim(substr($written, $cut), '=');
        if (str_contains($head, '=') || str_contains($last, '=') || ($written !== '' && \strlen($last) < 2)) {
            return null;
        }
        $symbols = $head . $last;
        $padded = $symbols . str_repeat('A', (4 - \strlen($symbols) % 4) % 4);
        // Whole groups of base64's own symbols, which always decode.
        $bytes = (string) base64_decode($padded, true);

        // The `A`s added stand for bits that are no byte: what the symbols hold is cut to whole bytes.
        return substr($bytes, 0, intdiv(\strlen($symbols) * 6, 8));
    }
}
