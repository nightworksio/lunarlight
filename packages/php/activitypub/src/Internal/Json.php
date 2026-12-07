<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\Internal;

/**
 * A document read as JSON, as RFC 8259 defines it, within a depth, with a key written twice
 * noticed: the reader `lunarlight-json` is in Rust, and this one answers the same.
 *
 * PHP's own `json_decode()` keeps the last of two keys without a word, reads a number as a float
 * that loses what was written, and counts its depth another way, so a document is read here.
 *
 * A value is `null`, a bool, a string, a {@see JsonNumber}, a list, or a {@see JsonObject}.
 *
 * @internal
 */
final class Json
{
    private const string SPACE = '/\G[ \t\n\r]*/';
    private const string NUMBER = '/\G-?(?:0|[1-9][0-9]*)(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?(?![0-9])/';
    private const string PLAIN = '/\G[^"\\\\\x00-\x1F]*/';
    private const array ESCAPES = [
        '"' => '"',
        '\\' => '\\',
        '/' => '/',
        'b' => "\x08",
        'f' => "\x0C",
        'n' => "\n",
        'r' => "\r",
        't' => "\t",
    ];

    private int $at;

    private bool $repeated = false;

    private function __construct(private readonly string $text, private readonly int $depth)
    {
        $this->at = str_starts_with($text, "\u{FEFF}") ? 3 : 0;
    }

    /**
     * `text`, which is UTF-8, read as one JSON value with at most `depth` arrays and objects open
     * at once: the value and whether an object of it has a key twice, or `too_deep` or `not_json`.
     *
     * @return array{mixed, bool}|string
     */
    public static function parse(string $text, int $depth): array|string
    {
        $reader = new self($text, $depth);
        try {
            $value = $reader->value(0);
            $reader->space();
            if ($reader->at < \strlen($text)) {
                return 'not_json';
            }

            return [$value, $reader->repeated];
        } catch (Unread $unread) {
            return $unread->wrong;
        }
    }

    private function space(): void
    {
        $this->match(self::SPACE);
    }

    /** The value here, inside `open` arrays and objects. */
    private function value(int $open): mixed
    {
        $this->space();
        $first = $this->text[$this->at] ?? '';
        if ($first === '{' || $first === '[') {
            if ($open >= $this->depth) {
                throw new Unread('too_deep');
            }
            ++$this->at;

            return $first === '{' ? $this->object($open + 1) : $this->array($open + 1);
        }
        if ($first === '"') {
            return $this->string();
        }
        $number = $this->match(self::NUMBER);
        if ($number !== null) {
            return new JsonNumber($number);
        }
        foreach (['true' => true, 'false' => false, 'null' => null] as $word => $meant) {
            if (substr_compare($this->text, $word, $this->at, \strlen($word)) === 0) {
                $this->at += \strlen($word);

                return $meant;
            }
        }

        throw new Unread('not_json');
    }

    private function object(int $open): JsonObject
    {
        $members = [];
        if ($this->closes('}')) {
            return new JsonObject($members);
        }
        do {
            $this->space();
            if (($this->text[$this->at] ?? '') !== '"') {
                throw new Unread('not_json');
            }
            $key = $this->string();
            $this->space();
            $this->expect(':');
            $value = $this->value($open);
            $this->repeated = $this->repeated || \array_key_exists($key, $members);
            $members[$key] = $value;
        } while ($this->next('}'));

        return new JsonObject($members);
    }

    /** @return list<mixed> */
    private function array(int $open): array
    {
        $items = [];
        if ($this->closes(']')) {
            return $items;
        }
        do {
            $items[] = $this->value($open);
        } while ($this->next(']'));

        return $items;
    }

    /** Whether the bracket `close` follows at once, which it passes. */
    private function closes(string $close): bool
    {
        $this->space();
        $closes = ($this->text[$this->at] ?? '') === $close;
        $this->at += (int) $closes;

        return $closes;
    }

    /** Whether a comma follows, or else the bracket `close`, each of which it passes. */
    private function next(string $close): bool
    {
        $this->space();
        $byte = $this->text[$this->at] ?? '';
        if ($byte === ',' || $byte === $close) {
            ++$this->at;

            return $byte === ',';
        }

        throw new Unread('not_json');
    }

    private function expect(string $character): void
    {
        if (($this->text[$this->at] ?? '') !== $character) {
            throw new Unread('not_json');
        }
        ++$this->at;
    }

    /** The string whose opening quote is here. */
    private function string(): string
    {
        ++$this->at;
        $said = '';
        for (;;) {
            $said .= $this->match(self::PLAIN) ?? '';
            $byte = $this->text[$this->at] ?? '';
            ++$this->at;
            if ($byte === '"') {
                return $said;
            }
            if ($byte !== '\\') {
                // A control character, or the end of the text.
                throw new Unread('not_json');
            }
            $said .= $this->escape();
        }
    }

    /** The character the escape after a backslash stands for, as UTF-8. */
    private function escape(): string
    {
        $kind = $this->text[$this->at] ?? '';
        ++$this->at;
        if (isset(self::ESCAPES[$kind])) {
            return self::ESCAPES[$kind];
        }
        $high = $kind === 'u' ? $this->hex() : -1;
        if ($high >= 0xD800 && $high < 0xDC00) {
            $this->expect('\\');
            $this->expect('u');
            $low = $this->hex();
            if ($low >= 0xDC00 && $low < 0xE000) {
                return self::utf8(0x10000 + (($high - 0xD800) << 10) + ($low - 0xDC00));
            }
        } elseif ($high >= 0 && ($high < 0xDC00 || $high >= 0xE000)) {
            return self::utf8($high);
        }

        // Another escape, or half of a character.
        throw new Unread('not_json');
    }

    private function hex(): int
    {
        $digits = substr($this->text, $this->at, 4);
        if (preg_match('/^[0-9a-fA-F]{4}$/D', $digits) !== 1) {
            throw new Unread('not_json');
        }
        $this->at += 4;

        return (int) hexdec($digits);
    }

    /** The code point `point` as UTF-8. */
    private static function utf8(int $point): string
    {
        return match (true) {
            $point < 0x80 => \chr($point),
            $point < 0x800 => \chr(0xC0 | $point >> 6) . \chr(0x80 | $point & 0x3F),
            $point < 0x10000 => \chr(0xE0 | $point >> 12) . \chr(0x80 | $point >> 6 & 0x3F) . \chr(0x80 | $point & 0x3F),
            default => \chr(0xF0 | $point >> 18) . \chr(0x80 | $point >> 12 & 0x3F)
                . \chr(0x80 | $point >> 6 & 0x3F) . \chr(0x80 | $point & 0x3F),
        };
    }

    /** What `pattern` matches here, which it passes, or nothing where it matches nothing. */
    private function match(string $pattern): ?string
    {
        if (preg_match($pattern, $this->text, $found, 0, $this->at) !== 1) {
            return null;
        }
        $this->at += \strlen($found[0]);

        return $found[0];
    }
}
