<?php

declare(strict_types=1);

namespace Lunarlight\Csv;

use RuntimeException;

/**
 * Why a file was refused, and where.
 *
 * It holds nothing of the file: a cell may be anything its author wrote, a credential included,
 * and an error is the thing most often printed. Its line says where to look instead.
 */
final class CsvError extends RuntimeException
{
    /** @internal */
    public function __construct(
        /** What is wrong. */
        public readonly Reason $reason,
        private readonly ?int $onLine = null,
        private readonly ?int $byte = null,
        private readonly ?int $limit = null,
    ) {
        $said = ($onLine === null ? '' : "line {$onLine}: ") . $reason->says();
        $said .= $byte === null ? '' : ", at byte {$byte}";
        $unit = match ($reason) {
            Reason::TooManyRows => 'rows',
            Reason::TooManyCells, Reason::TooManyFileCells => 'cells',
            default => 'bytes',
        };
        parent::__construct($said . ($limit === null ? '' : ", which is {$limit} {$unit}"));
    }

    /** The line it is on, counted from one at `\n`, or `null` for what is about the whole file. */
    public function line(): ?int
    {
        return $this->onLine;
    }

    /** The byte of the file that is not text, its byte order mark counted, or `null` for every other reason. */
    public function at(): ?int
    {
        return $this->byte;
    }

    /** The limit the file passed, for a reason that is one. */
    public function most(): ?int
    {
        return $this->limit;
    }

    /** What is wrong, in `snake_case`: the name of the {@see CsvError::reason()}, the same in every language. */
    public function kind(): string
    {
        return $this->reason->value;
    }

    /** What is wrong. */
    public function reason(): Reason
    {
        return $this->reason;
    }
}
