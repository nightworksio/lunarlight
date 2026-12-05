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
        $reason = null;
        set_error_handler(static function (int $level, string $message) use (&$reason): bool {
            $reason ??= $message;

            return true;
        });
        try {
            $read = preg_match($this->delimited, '');
        } finally {
            restore_error_handler();
        }
        // Without a reason the pattern was read, and the search was given up.
        if ($read === false && $reason !== null) {
            throw InvalidRule::pattern($name, $reason);
        }
    }

    /** Whether it is found in `text`, or nothing where that could not be read. */
    public function in(#[SensitiveParameter] string $text): ?bool
    {
        $found = preg_match($this->delimited, $text);

        return $found === false ? null : $found === 1;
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
        $last = -1;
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
            $found[] = array_values($groups);
            $at = $last = $end;
        }

        return $found;
    }
}
