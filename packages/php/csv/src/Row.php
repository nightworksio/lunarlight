<?php

declare(strict_types=1);

namespace Lunarlight\Csv;

use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\Text;
use SensitiveParameter;
use SensitiveParameterValue;

/**
 * One row of a file: the line it starts on, and its cells.
 *
 * A dump shows its cells by their count alone: they are held in a `SensitiveParameterValue` and
 * read through {@see Row::cells()}, so neither `var_export`, a cast to an array nor `json_encode`
 * reads them, and a row is not serialised.
 */
final readonly class Row
{
    /** Its cells, out of every dump's reach. */
    private SensitiveParameterValue $cells;

    /**
     * @param list<string> $cells its cells, without their quotes
     *
     * @internal
     */
    public function __construct(
        /** The line it starts on, counted from one at `\n`. */
        public int $line,
        #[SensitiveParameter]
        array $cells = [],
    ) {
        $this->cells = new SensitiveParameterValue($cells);
    }

    /** @return list<string> Its cells, without their quotes, in the order of the row. */
    public function cells(): array
    {
        /** @var list<string> */
        return $this->cells->getValue();
    }

    /** The cell at `index`, from 0, or the empty text where the row is shorter. */
    public function cell(int $index): string
    {
        return $this->cells()[$index] ?? '';
    }

    /** Whether no cell holds anything but white space, as the empty line at the end of an export does not. */
    public function isBlank(): bool
    {
        return Lists::all(
            $this->cells(),
            static fn(#[SensitiveParameter] string $cell): bool => Text::trimmed($cell) === '',
        );
    }

    /**
     * Which line the row starts on and how many cells it has, and never what they hold.
     *
     * @return array{line: int, cells: int}
     */
    public function __debugInfo(): array
    {
        return ['line' => $this->line, 'cells' => \count($this->cells())];
    }
}
