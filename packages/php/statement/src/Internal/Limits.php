<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use SensitiveParameter;

/**
 * How much of a file the reader will take. A cap on an upload is a cap on the file, not on what the
 * file expands into, so each thing that grows with the input has a limit of its own, and a file
 * past one is refused with the limit named, before anything is built from it.
 *
 * @internal
 */
final readonly class Limits
{
    /** The defaults, which fit every statement a bank exports for one account over several years. */
    public const array DEFAULTS = [
        'bytes' => 16 * 1024 * 1024,
        'line' => 65_536,
        'lines' => 100_000,
        'field' => 16_384,
        'entries' => 20_000,
        'depth' => 64,
        'cells' => 16_384,
        'file_cells' => 1_048_576,
    ];

    public function __construct(
        public int $bytes = self::DEFAULTS['bytes'],
        public int $line = self::DEFAULTS['line'],
        public int $lines = self::DEFAULTS['lines'],
        public int $field = self::DEFAULTS['field'],
        public int $entries = self::DEFAULTS['entries'],
        public int $depth = self::DEFAULTS['depth'],
        public int $cells = self::DEFAULTS['cells'],
        public int $file_cells = self::DEFAULTS['file_cells'],
    ) {}

    /** Refuses `bytes` when they are more than the limit. Every reader asks this first. */
    public function admit(#[SensitiveParameter] string $bytes): void
    {
        if (\strlen($bytes) > $this->bytes) {
            throw Refused::tooLarge($this->bytes);
        }
    }

    /** Refuses the line numbered `line` when it is too long, or the file has run past its lines. */
    public function admitLine(int $line, #[SensitiveParameter] string $text): void
    {
        if ($line > $this->lines) {
            throw Refused::tooManyLines($this->lines);
        }
        if (\strlen($text) > $this->line) {
            throw Refused::lineTooLong($line, $this->line);
        }
    }

    /** Refuses a file whose entries now number `count`, when that is past the limit. */
    public function admitEntries(int $count): void
    {
        if ($count > $this->entries) {
            throw Refused::tooManyEntries($this->entries);
        }
    }
}
