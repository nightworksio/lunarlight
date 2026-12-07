<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

use SensitiveParameter;

/**
 * The characters of a text and the place the scanner is at in them. Each step past a character
 * moves the place with it, and says whether all that is on the line so far is white space. Part of
 * the scanner written after that of `saphyr-parser`, whose licence is in
 * `LICENSE-saphyr-parser.txt`.
 *
 * @internal
 */
final class Cursor
{
    public readonly Input $input;

    /** Where the scanner is: the character from 0, the line from 1 and the column from 0. */
    public int $index = 0;

    public int $line = 1;

    public int $col = 0;

    /** Whether all that is on the line so far is white space. */
    public bool $leadingWhitespace = true;

    /** @param list<string> $chars */
    public function __construct(#[SensitiveParameter] array $chars)
    {
        $this->input = new Input($chars);
    }

    /** Where the scanner is. */
    public function mark(): Marker
    {
        return new Marker($this->index, $this->line, $this->col);
    }

    /** Moves the place on by `by` characters, to the start of the next line where `line` says. */
    public function moved(int $by, bool $line = false): void
    {
        $this->index += $by;
        if ($line) {
            ++$this->line;
            $this->col = 0;
        } else {
            $this->col += $by;
        }
    }

    public function skipBlank(): void
    {
        $this->input->skip();
        $this->moved(1);
    }

    public function skipNonBlank(): void
    {
        $this->input->skip();
        $this->moved(1);
        $this->leadingWhitespace = false;
    }

    public function skipNNonBlank(int $count): void
    {
        $this->input->skipN($count);
        $this->moved($count);
        $this->leadingWhitespace = false;
    }

    public function skipNl(): void
    {
        $this->input->skip();
        $this->moved(1, true);
        $this->leadingWhitespace = true;
    }

    public function skipLinebreak(): void
    {
        if ($this->input->next2Are("\r", "\n")) {
            $this->skipBlank();
            $this->skipNl();
        } elseif ($this->input->nextIsBreak()) {
            $this->skipNl();
        }
    }

    public function skipBreak(): void
    {
        if ($this->input->next2Are("\r", "\n")) {
            $this->skipBlank();
        }
        $this->skipNl();
    }

    /** @return array{tabs: bool, spaces: bool} */
    public function skipWsToEol(bool $tabs): array
    {
        [$count, $result] = $this->input->skipWsToEol($tabs);
        $this->moved($count);
        // Skipping stops at a byte order mark. Unless it starts the line, it is inside a document.
        if ($this->col > 0 && $this->input->peek() === Characters::BOM) {
            throw new ScanError($this->mark(), 'a byte order mark must not appear inside a document');
        }
        if (\is_string($result)) {
            throw new ScanError($this->mark(), $result);
        }

        return $result;
    }
}
