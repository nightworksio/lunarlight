<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\Internal;

use Lunarlight\Bytes\Utf8;
use UnexpectedValueException;

/**
 * A structured field's dictionary (RFC 9651), as `Content-Digest` is written: read as
 * `lunarlight-http` reads one, keeping of each member only whether it is a byte sequence, and its
 * bytes.
 *
 * A reader goes from the start of the field, and throws where it is no dictionary; nothing is
 * said of where.
 *
 * @internal
 */
final class Structured
{
    private const string ALPHABET = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';
    private const string KEY = '/\G[a-z*][a-z0-9_\-.*]*/';
    private const string TOKEN = '/\G[A-Za-z*][A-Za-z0-9!#$%&\'*+\-.^_`|~:\/]*/';
    private const string DIGITS = '/\G[0-9]*/';
    private const string WRITTEN = '/\G[A-Za-z0-9+\/=]*/';

    private int $at = 0;

    private function __construct(private readonly string $text) {}

    /**
     * The members of the dictionary `text`, by their keys in the order each was first written,
     * each its bytes where it is a byte sequence and nothing where it is anything else, or nothing
     * where it is no dictionary.
     *
     * @return ?list<array{string, ?string}>
     */
    public static function dictionary(string $text): ?array
    {
        $reader = new self(trim($text, ' '));
        /** @var array<string, array{string, ?string}> $members */
        $members = [];
        try {
            while (!$reader->done()) {
                $key = $reader->key();
                $member = $reader->eat('=') ? $reader->member() : $reader->parameters();
                // A key written again keeps its place, and takes the later value.
                $members["k{$key}"] = [$key, $member];
                if ($reader->listEnds()) {
                    break;
                }
            }
        } catch (UnexpectedValueException) {
            return null;
        }

        return array_values($members);
    }

    /**
     * The bytes the base64 `written` holds, read as a field's byte sequence is: padded or not,
     * with bits left over, and with padding only at the end of its last group.
     */
    public static function lenient(string $written): ?string
    {
        $length = \strlen($written);
        $remainder = $length % 4;
        $cut = $remainder === 0 ? max($length - 4, 0) : $length - $remainder;
        $unpadded = rtrim(substr($written, $cut), '=');
        $sound = !str_contains(substr($written, 0, $cut), '=')
            && !str_contains($unpadded, '=')
            && ($written === '' || \strlen($unpadded) >= 2);
        if (!$sound) {
            return null;
        }
        $symbols = substr($written, 0, $cut) . $unpadded;
        $out = '';
        $bits = 0;
        $held = 0;
        foreach (str_split($symbols) as $symbol) {
            $bits = (($bits << 6) | (int) strpos(self::ALPHABET, $symbol)) & 0xFFFF;
            $held += 6;
            if ($held >= 8) {
                $held -= 8;
                $out .= \chr(($bits >> $held) & 0xFF);
            }
        }

        return $out;
    }

    private function done(): bool
    {
        return $this->at >= \strlen($this->text);
    }

    private function peek(): string
    {
        return $this->text[$this->at] ?? '';
    }

    private function eat(string $character): bool
    {
        $found = $this->peek() === $character;
        $this->at += (int) $found;

        return $found;
    }

    private function take(): string
    {
        if ($this->done()) {
            throw new UnexpectedValueException();
        }

        return $this->text[$this->at++];
    }

    private function match(string $pattern): string
    {
        $found = preg_match($pattern, $this->text, $matched, 0, $this->at) === 1 ? $matched[0] : '';
        $this->at += \strlen($found);

        return $found;
    }

    private function spaces(): void
    {
        $this->at += strspn($this->text, " \t", $this->at);
    }

    private function listEnds(): bool
    {
        $this->spaces();
        if ($this->done()) {
            return true;
        }
        if (!$this->eat(',')) {
            throw new UnexpectedValueException();
        }
        $this->spaces();
        if ($this->done()) {
            throw new UnexpectedValueException();
        }

        return false;
    }

    private function member(): ?string
    {
        if (!$this->eat('(')) {
            return $this->item();
        }
        for (;;) {
            $this->at += strspn($this->text, ' ', $this->at);
            if ($this->eat(')')) {
                return $this->parameters();
            }
            $this->item();
            if ($this->peek() !== ' ' && $this->peek() !== ')') {
                throw new UnexpectedValueException();
            }
        }
    }

    private function item(): ?string
    {
        $bare = $this->bare();
        $this->parameters();

        return $bare;
    }

    /** Passes over the parameters here: what an item's parameters say is not read. */
    private function parameters(): null
    {
        while ($this->eat(';')) {
            $this->at += strspn($this->text, ' ', $this->at);
            $this->key();
            if ($this->eat('=')) {
                $this->bare();
            }
        }

        return null;
    }

    private function key(): string
    {
        $key = $this->match(self::KEY);

        return $key === '' ? throw new UnexpectedValueException() : $key;
    }

    private function bare(): ?string
    {
        $first = $this->peek();
        if ($first === ':') {
            return $this->bytes();
        }
        if ($first === '-' || ctype_digit($first)) {
            $this->number();
        } elseif ($first === '"') {
            $this->string();
        } elseif ($first !== '' && ($first === '*' || ctype_alpha($first))) {
            $this->match(self::TOKEN);
        } elseif ($first === '?') {
            ++$this->at;
            if (!\in_array($this->take(), ['0', '1'], true)) {
                throw new UnexpectedValueException();
            }
        } elseif ($first === '@') {
            ++$this->at;
            if (!$this->number()) {
                throw new UnexpectedValueException();
            }
        } elseif ($first === '%') {
            $this->display();
        } else {
            throw new UnexpectedValueException();
        }

        return null;
    }

    /** Reads a number, and says whether it is an integer. */
    private function number(): bool
    {
        $this->eat('-');
        $whole = $this->match(self::DIGITS);
        if ($whole === '') {
            throw new UnexpectedValueException();
        }
        if (!$this->eat('.')) {
            return \strlen($whole) <= 15 ? true : throw new UnexpectedValueException();
        }
        $fraction = $this->match(self::DIGITS);
        if (\strlen($whole) > 12 || $fraction === '' || \strlen($fraction) > 3) {
            throw new UnexpectedValueException();
        }

        return false;
    }

    private function string(): void
    {
        ++$this->at;
        for (;;) {
            $character = $this->take();
            if ($character === '"') {
                return;
            }
            if ($character === '\\') {
                if (!\in_array($this->take(), ['"', '\\'], true)) {
                    throw new UnexpectedValueException();
                }
            } elseif ($character < ' ' || $character > '~') {
                throw new UnexpectedValueException();
            }
        }
    }

    private function bytes(): string
    {
        ++$this->at;
        $written = $this->match(self::WRITTEN);
        if (!$this->eat(':')) {
            throw new UnexpectedValueException();
        }

        return self::lenient($written) ?? throw new UnexpectedValueException();
    }

    private function display(): void
    {
        ++$this->at;
        if (!$this->eat('"')) {
            throw new UnexpectedValueException();
        }
        $bytes = '';
        for (;;) {
            $character = $this->take();
            if ($character === '"') {
                break;
            }
            if ($character === '%') {
                $hex = $this->take() . $this->take();
                if (preg_match('/^[0-9a-f]{2}$/D', $hex) !== 1) {
                    throw new UnexpectedValueException();
                }
                $bytes .= \chr((int) hexdec($hex));
            } elseif ($character < ' ' || $character > '~') {
                throw new UnexpectedValueException();
            } else {
                $bytes .= $character;
            }
        }
        // What the escapes write must be UTF-8.
        if (!Utf8::is($bytes)) {
            throw new UnexpectedValueException();
        }
    }
}
