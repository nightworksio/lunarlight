<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Internal;

use Lunarlight\Bytes\Utf8;
use Lunarlight\Redact\InvalidRule;
use SensitiveParameter;

/**
 * Reading a caller's pattern, and writing it out as one that means the same to every
 * engine.
 *
 * What is read is what the Rust, PCRE and JavaScript engines read alike: no flags, no
 * look-around, and classes that are ASCII. Anything else is refused rather than read as
 * something near it, because each engine reads it its own way: `\<` is a word's start in
 * Rust and a `<` elsewhere, `\v` is one byte in Rust and five in PCRE. What is written out
 * names every byte, so that no engine is left a sign to read its own way, and a character
 * of several bytes is one thing a count applies to.
 *
 * A pattern is also refused for what it would cost: groups more than {@see self::DEEPEST}
 * deep, and more than {@see self::MOST} steps once its counts are written out, which is
 * how an engine that follows every way at once holds it.
 *
 * @internal
 */
final class Syntax
{
    /**
     * The most steps a pattern may make once its counts are written out. It keeps each
     * engine quick, as `(?:a{1000}){1000}` is a million, and the compiled pattern within
     * the 64 KiB PCRE holds, where a class of bytes is 33.
     */
    public const int MOST = 1_800;

    /** The deepest that groups go. */
    public const int DEEPEST = 100;

    /** The escapes that every engine reads alike, but for `\xHH` and a sign. */
    private const array ESCAPES = [
        'd' => '0123456789',
        'w' => '0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ_abcdefghijklmnopqrstuvwxyz',
        's' => "\t\n\x0B\x0C\r ",
        't' => "\t",
        'n' => "\n",
        'v' => "\x0B",
        'f' => "\x0C",
        'r' => "\r",
    ];

    private int $at = 0;

    private int $depth = 0;

    /** Whether the group that captures has been read: only the first does. */
    private bool $grouped = false;

    private function __construct(
        private readonly string $name,
        #[SensitiveParameter]
        private readonly string $source,
    ) {}

    /**
     * `source` written so that every engine reads it alike.
     *
     * @throws InvalidRule where it cannot be read
     */
    public static function written(string $name, #[SensitiveParameter] string $source): string
    {
        $reader = new self($name, $source);
        if (!Utf8::is($source)) {
            $reader->refuse('it is not UTF-8');
        }
        [$text, $steps] = $reader->alternatives();
        if ($reader->at < \strlen($source)) {
            $reader->refuse('unopened group');
        }
        // The step that is a match, after all the others.
        if ($steps + 1 > self::MOST) {
            $reader->refuse('it is too long');
        }

        return $text;
    }

    /** @throws InvalidRule */
    private function refuse(string $reason): never
    {
        throw InvalidRule::pattern($this->name, "{$reason} at {$this->at}");
    }

    /** Whether `text` is next, and then past it. */
    private function eat(#[SensitiveParameter] string $text): bool
    {
        $found = substr_compare($this->source, $text, $this->at, \strlen($text)) === 0;
        if ($found) {
            $this->at += \strlen($text);
        }

        return $found;
    }

    private function next(): string
    {
        return $this->source[$this->at] ?? '';
    }

    /** @return array{string, int} */
    private function alternatives(): array
    {
        $texts = [];
        $steps = 0;
        do {
            [$text, $more] = $this->sequence();
            $texts[] = $text;
            // Each alternative is a way to go, and the step that chooses it.
            $steps += $more + 1;
        } while ($this->eat('|'));

        return [implode('|', $texts), $steps];
    }

    /** @return array{string, int} */
    private function sequence(): array
    {
        $text = '';
        $steps = 0;
        while (!\in_array($next = $this->next(), ['', '|', ')'], true)) {
            if ($next === '^' || $next === '$') {
                // Only Rust lets an anchor be repeated, so no count may follow one.
                ++$this->at;
                $part = [$next, 1];
            } else {
                $part = $this->repeated($this->single());
            }
            $text .= $part[0];
            $steps += $part[1];
        }

        return [$text, $steps];
    }

    /** @return array{string, int} */
    private function single(): array
    {
        if ($this->eat('(')) {
            return $this->group();
        }
        if ($this->eat('[')) {
            return [self::class($this->set()), 1];
        }
        if ($this->eat('.')) {
            return [self::class(count_chars("\n", 4)), 1];
        }
        if (\in_array($this->next(), ['*', '+', '?', '{'], true)) {
            $this->refuse('there is nothing to repeat');
        }
        // Outside of a class, a character that is several bytes is all of them. What
        // its first byte says of its length is so, because the pattern is UTF-8.
        $first = \ord($this->next());
        if ($first >= 0x80) {
            $length = $first >= 0xF0 ? 4 : ($first >= 0xE0 ? 3 : 2);
            $bytes = '';
            foreach (str_split(substr($this->source, $this->at, $length)) as $byte) {
                $bytes .= self::hex($byte);
            }
            $this->at += $length;

            return ["(?:{$bytes})", $length];
        }

        return [self::class($this->character()), 1];
    }

    /** @return array{string, int} */
    private function group(): array
    {
        $captures = !$this->eat('?:') && !$this->grouped;
        $this->grouped = $this->grouped || $captures;
        if (++$this->depth > self::DEEPEST) {
            $this->refuse('it is too deep');
        }
        [$text, $steps] = $this->alternatives();
        --$this->depth;
        if (!$this->eat(')')) {
            $this->refuse('unclosed group');
        }

        // A group that captures has the steps that open and close it.
        return $captures ? ["({$text})", $steps + 2] : ["(?:{$text})", $steps];
    }

    /**
     * `part` with the count that follows it, if one does.
     *
     * @param array{string, int} $part
     *
     * @return array{string, int}
     */
    private function repeated(#[SensitiveParameter] array $part): array
    {
        [$text, $steps] = $part;
        $sign = $this->next();
        if (\in_array($sign, ['*', '+', '?'], true)) {
            ++$this->at;
            [$least, $most] = [$sign === '+' ? 1 : 0, $sign === '?' ? 1 : null];
            $written = $sign;
        } else {
            $counted = $this->counted();
            if ($counted === null) {
                return $part;
            }
            [$least, $most] = $counted;
            $written = match ($most) {
                $least => "{{$least}}",
                null => "{{$least},}",
                default => "{{$least},{$most}}",
            };
        }
        $lazy = $this->eat('?') ? '?' : '';
        // As an engine that follows every way at once holds it: each copy that has to be
        // there is the part and a step, each that may be is the part and two, and where
        // there is no most, one copy loops.
        $optional = $most === null ? $steps + 1 : ($most - $least) * ($steps + 2);

        // A part counted no times is still held, by PCRE, so it costs what it is once.
        return ["{$text}{$written}{$lazy}", max($least * ($steps + 1) + $optional, $steps)];
    }

    /**
     * The least and the most of a count in braces, where one is next. What is not one is
     * left, to be refused as a brace with nothing to repeat.
     *
     * @return ?array{int, ?int}
     */
    private function counted(): ?array
    {
        if (preg_match('/\G\{([0-9]+)(,?)([0-9]*)\}/', $this->source, $found, 0, $this->at) !== 1) {
            return null;
        }
        $this->at += \strlen($found[0]);
        $least = self::number($found[1]);
        $most = $found[2] === '' ? $least : ($found[3] === '' ? null : self::number($found[3]));
        if ($most !== null && $most < $least) {
            $this->refuse('the most is fewer than the least');
        }

        return [$least, $most];
    }

    /**
     * The number `digits` writes. A number above {@see self::MOST} is read as that, which is
     * too many steps whatever it counts.
     */
    private static function number(#[SensitiveParameter] string $digits): int
    {
        return min((int) $digits, self::MOST);
    }

    /** The bytes between brackets, as a string of each once. */
    private function set(): string
    {
        $inverted = $this->eat('^');
        $bytes = '';
        do {
            // A bracket and a doubled sign within a class are an operation to some engines.
            $operation = preg_match('/\G(?:[][]|&&|--|~~)/', $this->source, offset: $this->at) === 1;
            if ($this->next() === '' || $operation) {
                $this->refuse('a class that is empty, unclosed or read differently elsewhere');
            }
            $bytes .= $this->range();
        } while (!$this->eat(']'));

        return count_chars($bytes, $inverted ? 4 : 3);
    }

    /** The bytes of the range or the character next. */
    private function range(): string
    {
        $first = $this->character();
        // A dash before the closing bracket is a dash.
        if (\strlen($first) !== 1 || $this->next() !== '-' || ($this->source[$this->at + 1] ?? '') === ']') {
            return $first;
        }
        ++$this->at;
        $last = $this->character();
        if (\strlen($last) !== 1 || \ord($last) < \ord($first)) {
            $this->refuse('a range that goes nowhere');
        }

        return implode(array_map(\chr(...), range(\ord($first), \ord($last))));
    }

    /**
     * The byte that is written next, or the class of bytes, as a string of each once. A
     * class is never one byte, so the length tells them apart.
     */
    private function character(): string
    {
        $next = $this->next();
        if ($next !== '\\') {
            if ($next === '' || \ord($next) >= 0x80) {
                $this->refuse('a character that is not ASCII');
            }
            ++$this->at;

            return $next;
        }
        $letter = $this->source[$this->at + 1] ?? '';
        $hex = substr($this->source, $this->at + 2, 2);
        [$character, $length] = match (true) {
            $letter === 'x' && \strlen($hex) === 2 && ctype_xdigit($hex) => [\chr((int) hexdec($hex)), 4],
            isset(self::ESCAPES[$letter]) => [self::ESCAPES[$letter], 2],
            preg_match('/^[!-\/:-@[-`{-~]$/D', $letter) === 1 => [$letter, 2],
            default => $this->refuse('an escape that is not known'),
        };
        $this->at += $length;

        return $character;
    }

    /** A class of the runs of `bytes`, which are each once and in order. */
    private static function class(#[SensitiveParameter] string $bytes): string
    {
        if ($bytes === '') {
            // A class of no byte, which every engine reads as one.
            return '[^\x00-\xFF]';
        }
        $text = '';
        $length = \strlen($bytes);
        $at = 0;
        while ($at < $length) {
            // The run that starts here, of bytes that each follow the one before.
            $end = $at + 1;
            while ($end < $length && \ord($bytes[$end]) === \ord($bytes[$end - 1]) + 1) {
                ++$end;
            }
            $text .= self::hex($bytes[$at]) . ($end - 1 > $at ? '-' . self::hex($bytes[$end - 1]) : '');
            $at = $end;
        }

        return "[{$text}]";
    }

    private static function hex(string $byte): string
    {
        return \sprintf('\x%02X', \ord($byte));
    }
}
