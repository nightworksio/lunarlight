<?php

declare(strict_types=1);

namespace Lunarlight\Doctor;

use JsonSerializable;
use Stringable;

/**
 * Where in a file a finding points: the file, and the line and column in it where the check
 * knows them.
 *
 * The file is written from the root of what the doctor looks at, with `/` between its parts,
 * and never as an absolute path: an absolute path names a machine and often a person, a report
 * is published and compared between machines, and an annotation is placed by the path from the
 * repository's root alone. Nothing here checks it, because what the root is belongs to the
 * doctor.
 *
 * Lines and columns count from one, as an editor shows them. A line below one means the line is
 * not known, and the location is then the file as a whole; a column below one is taken the
 * same way, and a column is only given with its line.
 */
final readonly class Location implements JsonSerializable, Stringable
{
    private function __construct(
        /** The file, as a path from the root of what the doctor looks at. */
        public string $file,
        /** The line, counted from one, or null where the finding is about the file as a whole. */
        public ?int $line,
        /** The column in the line, counted from one, or null where it is about the whole line. */
        public ?int $column,
    ) {}

    /** The file as a whole. */
    public static function inFile(string $file): self
    {
        return new self($file, null, null);
    }

    /** The line `line` of the file. Below one, it is the file as a whole. */
    public static function atLine(string $file, int $line): self
    {
        return new self($file, self::counted($line), null);
    }

    /**
     * The column `column` of the line `line` of the file. With a column below one it is the
     * whole line, and with a line below one it is the file as a whole, whatever the column.
     */
    public static function atColumn(string $file, int $line, int $column): self
    {
        $line = self::counted($line);

        return new self($file, $line, $line === null ? null : self::counted($column));
    }

    /** A line or a column as it is counted, from one, and null below one, where it is not known. */
    private static function counted(int $number): ?int
    {
        return $number >= 1 ? $number : null;
    }

    /** As a compiler writes one and an editor opens one: `app.toml`, `app.toml:3` or `app.toml:3:7`. */
    public function __toString(): string
    {
        $line = $this->line === null ? '' : ":{$this->line}";

        return $this->file . $line . ($this->column === null ? '' : ":{$this->column}");
    }

    /** @return array{file: string, line: ?int, column: ?int} */
    public function jsonSerialize(): array
    {
        return ['file' => $this->file, 'line' => $this->line, 'column' => $this->column];
    }
}
