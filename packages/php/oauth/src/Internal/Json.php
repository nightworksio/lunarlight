<?php

declare(strict_types=1);

namespace Lunarlight\OAuth\Internal;

use Lunarlight\Bytes\Utf8;
use SensitiveParameter;

/**
 * An answer's body, read as one JSON value as RFC 8259 defines it, as the Rust crate
 * `lunarlight-json` reads it.
 *
 * `json_decode` keeps the last of two members of one name, where another reader keeps the first,
 * so an answer that has one means two things; it is read here member by member instead, and
 * refused, at any depth. An object is a {@see JsonObject}, a number the {@see JsonNumber} that keeps how it was
 * written, and every other value the PHP value it is.
 *
 * @internal
 */
final class Json
{
    /** What is not JSON, or is deeper than is read. */
    private const string WRONG = 'wrong';

    private int $at = 0;

    private function __construct(
        #[SensitiveParameter]
        private readonly string $text,
        private readonly int $deepest,
    ) {}

    /**
     * The value `text` is, within `deepest` arrays and objects inside each other, or null where
     * it is not UTF-8, not JSON, deeper, or names a member of an object twice. A byte order mark
     * at its start is passed over.
     *
     * @return array{mixed}|null the value, in a list so that `null` is told from nothing
     */
    public static function read(#[SensitiveParameter] string $text, int $deepest): ?array
    {
        if (!Utf8::is($text)) {
            return null;
        }
        $reader = new self($text, $deepest);
        if (str_starts_with($text, "\u{feff}")) {
            $reader->at = 3;
        }
        try {
            $value = $reader->value(0);
            $reader->space();
            if ($reader->at !== \strlen($text)) {
                return null;
            }
        } catch (JsonWrong) {
            return null;
        }

        return [$value];
    }

    /** @throws JsonWrong */
    private function value(int $depth): mixed
    {
        $this->space();
        $byte = $this->text[$this->at] ?? '';

        return match (true) {
            $byte === '{' => $this->object($depth + 1),
            $byte === '[' => $this->array($depth + 1),
            $byte === '"' => $this->string(),
            $byte === '-' || ctype_digit($byte) => $this->number(),
            default => $this->word(),
        };
    }

    /** @throws JsonWrong */
    private function object(int $depth): JsonObject
    {
        $this->open($depth);
        $members = [];
        if (!$this->closes('}')) {
            do {
                $this->space();
                if (($this->text[$this->at] ?? '') !== '"') {
                    throw new JsonWrong(self::WRONG);
                }
                $name = $this->string();
                $this->space();
                $this->expect(':');
                if (\array_key_exists($name, $members)) {
                    throw new JsonWrong(self::WRONG);
                }
                $members[$name] = $this->value($depth);
            } while ($this->next('}'));
        }

        return new JsonObject($members);
    }

    /**
     * @return list<mixed>
     *
     * @throws JsonWrong
     */
    private function array(int $depth): array
    {
        $this->open($depth);
        $items = [];
        if (!$this->closes(']')) {
            do {
                $items[] = $this->value($depth);
            } while ($this->next(']'));
        }

        return $items;
    }

    /** @throws JsonWrong */
    private function open(int $depth): void
    {
        if ($depth > $this->deepest) {
            throw new JsonWrong(self::WRONG);
        }
        ++$this->at;
    }

    /** Whether the container closes at once, with `close`. */
    private function closes(#[SensitiveParameter] string $close): bool
    {
        $this->space();
        if (($this->text[$this->at] ?? '') === $close) {
            ++$this->at;

            return true;
        }

        return false;
    }

    /**
     * Whether another element follows, after a comma, or the container closes with `close`.
     *
     * @throws JsonWrong
     */
    private function next(#[SensitiveParameter] string $close): bool
    {
        $this->space();
        $byte = $this->text[$this->at] ?? '';
        if ($byte !== ',' && $byte !== $close) {
            throw new JsonWrong(self::WRONG);
        }
        ++$this->at;

        return $byte === ',';
    }

    /** @throws JsonWrong */
    private function expect(string $byte): void
    {
        if (($this->text[$this->at] ?? '') !== $byte) {
            throw new JsonWrong(self::WRONG);
        }
        ++$this->at;
    }

    /** @throws JsonWrong */
    private function string(): string
    {
        ++$this->at;
        $said = '';
        while (true) {
            $run = strcspn($this->text, "\"\\\x00\x01\x02\x03\x04\x05\x06\x07\x08\x09\x0a\x0b\x0c\x0d\x0e\x0f\x10\x11\x12\x13\x14\x15\x16\x17\x18\x19\x1a\x1b\x1c\x1d\x1e\x1f", $this->at);
            $said .= substr($this->text, $this->at, $run);
            $this->at += $run;
            $byte = $this->text[$this->at] ?? '';
            if ($byte === '"') {
                ++$this->at;

                return $said;
            }
            if ($byte !== '\\') {
                throw new JsonWrong(self::WRONG);
            }
            $said .= $this->escape();
        }
    }

    /** @throws JsonWrong */
    private function escape(): string
    {
        $kind = $this->text[$this->at + 1] ?? '';
        $this->at += 2;
        $simple = ['"' => '"', '\\' => '\\', '/' => '/', 'b' => "\x08", 'f' => "\f", 'n' => "\n", 'r' => "\r", 't' => "\t"];
        if (isset($simple[$kind])) {
            return $simple[$kind];
        }
        if ($kind !== 'u') {
            throw new JsonWrong(self::WRONG);
        }
        $code = $this->hex();
        if ($code >= 0xD800 && $code < 0xDC00) {
            if (substr($this->text, $this->at, 2) !== '\\u') {
                throw new JsonWrong(self::WRONG);
            }
            $this->at += 2;
            $low = $this->hex();
            if ($low < 0xDC00 || $low >= 0xE000) {
                throw new JsonWrong(self::WRONG);
            }
            $code = 0x10000 + ($code - 0xD800) * 0x400 + ($low - 0xDC00);
        } elseif ($code >= 0xDC00 && $code < 0xE000) {
            throw new JsonWrong(self::WRONG);
        }

        return self::character($code);
    }

    /** @throws JsonWrong */
    private function hex(): int
    {
        $digits = substr($this->text, $this->at, 4);
        if (preg_match('/^[0-9a-fA-F]{4}$/D', $digits) !== 1) {
            throw new JsonWrong(self::WRONG);
        }
        $this->at += 4;

        return (int) hexdec($digits);
    }

    /** The UTF-8 of the character `code`. */
    private static function character(int $code): string
    {
        return match (true) {
            $code < 0x80 => \chr($code),
            $code < 0x800 => \chr(0xC0 | $code >> 6) . \chr(0x80 | $code & 0x3F),
            $code < 0x10000 => \chr(0xE0 | $code >> 12) . \chr(0x80 | $code >> 6 & 0x3F) . \chr(0x80 | $code & 0x3F),
            default => \chr(0xF0 | $code >> 18) . \chr(0x80 | $code >> 12 & 0x3F)
                . \chr(0x80 | $code >> 6 & 0x3F) . \chr(0x80 | $code & 0x3F),
        };
    }

    /**
     * A number as JSON writes one. A digit right after it is part of what is wrong, not the
     * start of the next token: `01` is a zero before another digit.
     *
     * @throws JsonWrong
     */
    private function number(): JsonNumber
    {
        if (preg_match('/\G-?(?:0|[1-9][0-9]*)(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?(?![0-9])/', $this->text, $found, 0, $this->at) !== 1) {
            throw new JsonWrong(self::WRONG);
        }
        $this->at += \strlen($found[0]);

        return new JsonNumber($found[0]);
    }

    /** @throws JsonWrong */
    private function word(): ?bool
    {
        foreach (['true' => true, 'false' => false, 'null' => null] as $word => $value) {
            if (substr($this->text, $this->at, \strlen($word)) === $word) {
                $this->at += \strlen($word);

                return $value;
            }
        }
        throw new JsonWrong(self::WRONG);
    }

    /** Passes over the space JSON allows between tokens. */
    private function space(): void
    {
        $this->at += strspn($this->text, " \t\n\r", $this->at);
    }
}
