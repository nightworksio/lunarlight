<?php

declare(strict_types=1);

namespace Lunarlight\Csv;

use InvalidArgumentException;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Csv\Internal\Cutter;
use Lunarlight\Csv\Internal\Decoding;
use SensitiveParameter;

/**
 * How a file is read: its limits, its delimiter, and whether bytes that are not UTF-8 are read as
 * Windows-1252.
 *
 * The bytes are read as UTF-8, their byte order mark left out, or as UTF-16 in the byte order its
 * mark says, as Excel saves "Unicode text". The delimiter, unless the caller names one, is the one
 * of `,`, `;`, tab and `|` under which the first row has the most cells, cut as every row is; of
 * two with as many, the first in that order, and `,` where none cuts the first row at all.
 */
final readonly class Reading
{
    /** The delimiters a reading finds, in the order it prefers them. */
    public const array DELIMITERS = [',', ';', "\t", '|'];

    /** @throws InvalidArgumentException where `delimiter` is not one character of ASCII */
    public function __construct(
        private Limits $limits = new Limits(),
        private ?string $delimiter = null,
        private bool $windows1252 = false,
    ) {
        if ($delimiter !== null && (\strlen($delimiter) !== 1 || \ord($delimiter) > 0x7F)) {
            throw new InvalidArgumentException('a delimiter is one character of ASCII');
        }
    }

    /** The same reading, within `limits`. */
    public function limits(Limits $limits): self
    {
        return new self($limits, $this->delimiter, $this->windows1252);
    }

    /**
     * The same reading, cutting every row at `delimiter` rather than at the one found.
     *
     * @throws InvalidArgumentException where it is not one character of ASCII
     */
    public function delimiter(string $delimiter): self
    {
        return new self($this->limits, $delimiter, $this->windows1252);
    }

    /** The same reading, with bytes that are not UTF-8 read as Windows-1252. */
    public function windows1252(): self
    {
        return new self($this->limits, $this->delimiter, true);
    }

    /**
     * The rows of the file `bytes` hold.
     *
     * @throws CsvError for more bytes than are read, bytes that are not text, and what
     *                  {@see Reading::text()} refuses
     */
    public function read(#[SensitiveParameter] string $bytes): Table
    {
        [$text, $encoding, $marked] = Decoding::read($bytes, $this->limits->mostBytes(), $this->windows1252);
        [$rows, $delimiter] = $this->cut($text);

        return new Table($rows, $delimiter, $encoding, $marked);
    }

    /**
     * The text the file `bytes` hold is read as, before it is cut into rows, its byte order mark
     * left out: for a reader that looks at the text itself, as one that tells a file's format by
     * how it starts.
     *
     * @throws CsvError for more bytes than are read, or bytes that are not text
     */
    public function decode(#[SensitiveParameter] string $bytes): string
    {
        return Decoding::read($bytes, $this->limits->mostBytes(), $this->windows1252)[0];
    }

    /**
     * The rows of `text`, read already, which is UTF-8, its byte order mark left out.
     *
     * @throws CsvError for a text of more bytes than are read or that is not UTF-8, a quoted cell
     *                  that never closes, and each other limit the text passes
     */
    public function text(#[SensitiveParameter] string $text): Table
    {
        $most = $this->limits->mostBytes();
        if (\strlen($text) > $most) {
            throw new CsvError(Reason::TooLarge, limit: $most);
        }
        if (!Utf8::is($text)) {
            $read = Utf8::validUpTo($text);

            throw new CsvError(Reason::NotText, substr_count(substr($text, 0, $read), "\n") + 1, $read);
        }
        $marked = str_starts_with($text, Writer::MARK);
        [$rows, $delimiter] = $this->cut($marked ? substr($text, 3) : $text);

        return new Table($rows, $delimiter, Encoding::Utf8, $marked);
    }

    /**
     * The rows of `text`, and the delimiter they were cut at.
     *
     * @return array{list<Row>, string}
     *
     * @throws CsvError
     */
    private function cut(#[SensitiveParameter] string $text): array
    {
        $delimiter = $this->delimiter ?? $this->found($text);

        return [Cutter::rows($text, $delimiter, $this->limits), $delimiter];
    }

    /**
     * The delimiter under which the first row of `text` has the most cells. The first row is cut as
     * every row is, within the limit of a row and no other, and a first row that is refused under a
     * delimiter is no row under it.
     */
    private function found(#[SensitiveParameter] string $text): string
    {
        $first = new Limits(PHP_INT_MAX, PHP_INT_MAX, $this->limits->mostRowBytes(), PHP_INT_MAX);
        [$best, $most] = [',', 1];
        foreach (self::DELIMITERS as $delimiter) {
            try {
                $rows = Cutter::rows($text, $delimiter, $first, true);
            } catch (CsvError) {
                continue;
            }
            $count = \count(($rows[0] ?? null)?->cells() ?? []);
            if ($count > $most) {
                [$best, $most] = [$delimiter, $count];
            }
        }

        return $best;
    }
}
