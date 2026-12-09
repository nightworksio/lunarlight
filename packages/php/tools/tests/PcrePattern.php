<?php

declare(strict_types=1);

namespace Lunarlight\Tools\Tests;

/** A pattern of PCRE without its delimiters and flags, read into its alternatives. */
final class PcrePattern
{
    /** A comment, an option for what follows, or signs quoted between `\Q` and `\E`. */
    private const string UNREAD = '/^(?:\(\?#[^)]*\)|\(\?[a-zA-Z^-]+\)|\\\\Q.*?(?:\\\\E|$))/s';

    /** An anchor, an assertion an escape writes, or a verb. */
    private const string ASSERTION = '/^(?:[$^]|\\\\[bBAzZGK]|\(\*[^)]*\))/';

    /** What opens a group or a lookaround, its name or its options among it. */
    private const string OPENING = '/^\((?:\?(?:<?[=!]|P?<[^>=!]+>|\'[^\']+\'|[>|]|[a-zA-Z^-]*:))?/';

    /** A class, which may open with `]` and hold a class of POSIX's. */
    private const string CLASS_ = '/^\[\^?\]?(?:\[:[a-z]+:\]|\\\\.|[^]])*\]/s';

    /** One character, written as itself or as an escape. */
    private const string ONE = '/^(?:\\\\(?:[xopPgk]\{[^}]*\}|[pP][A-Za-z]|k<[^>]*>|g-?[0-9]+|c.|.)|.)/s';

    /** A quantifier, possessive or lazy. `{` and `{,}` with no number in them are no quantifier. */
    private const string QUANTIFIER = '/^(?:([*+?])|\{(?=,?[0-9])([0-9]*)(,?)([0-9]*)\})[+?]?/';

    private int $at = 0;

    /** @param bool $lines whether `^` holds at the start of every line, as under the `m` flag */
    public function __construct(private readonly string $source, private readonly bool $lines = false) {}

    /** @return list<list<PatternTerm>> */
    public function alternatives(): array
    {
        $all = [[]];
        while ($this->at < \strlen($this->source) && $this->source[$this->at] !== ')') {
            if ($this->source[$this->at] === '|') {
                ++$this->at;
                $all[] = [];
                continue;
            }
            $term = $this->term();
            if ($term !== null) {
                $all[\count($all) - 1][] = $this->quantified($term);
            }
        }

        return $all;
    }

    /** The term at the place reached, or null for what matches nothing and asserts nothing. */
    private function term(): ?PatternTerm
    {
        $unread = $this->taken(self::UNREAD);
        if ($unread !== '') {
            return str_starts_with($unread, '\\Q') && \strlen($unread) > 4 ? new PatternTerm(PatternTerm::ONE) : null;
        }
        $assertion = $this->taken(self::ASSERTION);
        if ($assertion !== '') {
            return new PatternTerm(match (true) {
                $assertion === '(*SKIP)' => PatternTerm::SKIP,
                ($assertion === '^' && !$this->lines)
                    || \in_array($assertion, ['\\A', '\\G', '(*FAIL)', '(*F)'], true) => PatternTerm::ANCHOR,
                default => PatternTerm::ASSERTION,
            });
        }
        $opening = $this->taken(self::OPENING);
        if ($opening !== '') {
            $from = $this->at;
            $inner = $this->alternatives();
            $text = substr($this->source, $from, $this->at - $from);
            ++$this->at;
            $kind = match (true) {
                $opening === '(?<!' => PatternTerm::BEHIND,
                preg_match('/^\(\?<?[=!]/', $opening) === 1 => PatternTerm::ASSERTION,
                default => PatternTerm::GROUP,
            };

            return new PatternTerm($kind, alternatives: $inner, text: $text);
        }
        $class = $this->taken(self::CLASS_);

        return new PatternTerm(PatternTerm::ONE, text: $class === '' ? $this->taken(self::ONE) : $class);
    }

    /** `term` with the quantifier after it, where one is. */
    private function quantified(PatternTerm $term): PatternTerm
    {
        if (preg_match(self::QUANTIFIER, substr($this->source, $this->at), $found) !== 1) {
            return $term;
        }
        $this->at += \strlen($found[0]);
        [, $sign, $least, $comma, $most] = $found + ['', '', '', '', ''];
        [$min, $max] = match ($sign) {
            '*' => [0, PHP_INT_MAX],
            '+' => [1, PHP_INT_MAX],
            '?' => [0, 1],
            default => [(int) $least, $comma === '' ? (int) $least : ($most === '' ? PHP_INT_MAX : (int) $most)],
        };

        return new PatternTerm($term->kind, $min, $max, $term->alternatives, $term->text);
    }

    /** What `pattern` matches at the place reached, which is then past it; nothing where it matches none. */
    private function taken(string $pattern): string
    {
        $taken = preg_match($pattern, substr($this->source, $this->at), $found) === 1 ? $found[0] : '';
        $this->at += \strlen($taken);

        return $taken;
    }
}
