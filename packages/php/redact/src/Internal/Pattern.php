<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Internal;

use Lunarlight\Redact\InvalidRule;
use SensitiveParameter;

/**
 * A pattern over the bytes of one line.
 *
 * It is written as the other languages write it, without delimiters or flags. PCRE
 * gives up on a search that costs too much, and answers as if nothing was found. Here
 * that is told apart, so that a rule which could not read a line removes it.
 *
 * @internal
 */
final readonly class Pattern
{
    private string $delimited;

    /** @throws InvalidRule where `pattern` cannot be read */
    public function __construct(string $name, string $pattern)
    {
        // No pattern has this byte in it, so nothing has to be escaped. `D` makes `$`
        // the end and nothing else.
        $this->delimited = "\x01{$pattern}\x01D";
        // A search of nothing fails where the pattern does not compile, and where PCRE gives up
        // on it under a limit set low enough. Only the first is the pattern's fault.
        if (@preg_match($this->delimited, '') === false && preg_last_error() === PREG_INTERNAL_ERROR) {
            throw InvalidRule::pattern($name, error_get_last()['message'] ?? '');
        }
    }

    /** Whether it is found in `text`, or nothing where that could not be read. */
    public function in(#[SensitiveParameter] string $text): ?bool
    {
        $found = preg_match($this->delimited, $text);

        return $found === false ? null : $found === 1;
    }

    /**
     * Where a match that starts at `from` in `text` ends, `from` where none does, or nothing
     * where it could not be read. The pattern begins with `\G`, which holds a match to the
     * place the look starts at.
     */
    public function reach(#[SensitiveParameter] string $text, int $from): ?int
    {
        $matched = preg_match($this->delimited, $text, $groups, PREG_OFFSET_CAPTURE, $from);
        if ($matched === false) {
            return null;
        }

        return $matched === 1 ? $groups[0][1] + \strlen($groups[0][0]) : $from;
    }

    /**
     * Every match in `line` with its groups, or nothing where it could not be read.
     *
     * @return ?list<list<array{?string, int}>>
     */
    public function all(#[SensitiveParameter] string $line): ?array
    {
        $length = \strlen($line);
        $found = [];
        $last = null;
        for ($at = 0; $at <= $length;) {
            $matched = preg_match($this->delimited, $line, $groups, PREG_OFFSET_CAPTURE | PREG_UNMATCHED_AS_NULL, $at);
            if ($matched === false) {
                return null;
            }
            if ($matched === 0) {
                break;
            }
            $end = $groups[0][1] + \strlen((string) $groups[0][0]);
            if ($end === $last && $end === $groups[0][1]) {
                // Nothing, where the last match ended: the next may start after it.
                ++$at;
                continue;
            }
            // No pattern names a group, so the groups are a list already: this tells the type.
            $found[] = /* @infection-ignore-all equivalent: the groups are a list already */ array_values($groups);
            $at = $last = $end;
        }

        return $found;
    }
}
