<?php

declare(strict_types=1);

namespace Lunarlight\Json;

use Lunarlight\Bytes\Lists;
use SensitiveParameter;

/**
 * JSON as RFC 8259 defines it, read as the Rust crate `lunarlight-json` reads it: every value
 * with the bytes it stands at, a key written twice noticed and never dropped, and the same
 * refusals by the same names.
 *
 * PHP's own `json_decode()` keeps the last of two keys without a word, reads a number as a float
 * that loses what was written, counts its depth another way, and says less of why it refuses, so
 * a text is read here.
 *
 * Only JSON is read: no comments, no comma after the last member, no quotes but `"`. A byte
 * order mark at its start is passed over. {@see Limits} bound the bytes and the depth read.
 */
final class Json
{
    /** How `json_encode` writes a string as `JSON.stringify` does: nothing escaped that it leaves. */
    private const int WRITTEN = JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_LINE_TERMINATORS
        | JSON_INVALID_UTF8_SUBSTITUTE | JSON_THROW_ON_ERROR;

    /** What an escape after a backslash stands for, but `\u`. */
    private const array ESCAPES = [
        '"' => '"', '\\' => '\\', '/' => '/', 'b' => "\x08", 'f' => "\x0C", 'n' => "\n", 'r' => "\r", 't' => "\t",
    ];

    /** A UTF-8 character, as RFC 3629 writes one. */
    private const string CHARACTER = '/\G(?:[\x00-\x7F]|[\xC2-\xDF][\x80-\xBF]|\xE0[\xA0-\xBF][\x80-\xBF]'
        . '|[\xE1-\xEC\xEE\xEF][\x80-\xBF]{2}|\xED[\x80-\x9F][\x80-\xBF]|\xF0[\x90-\xBF][\x80-\xBF]{2}'
        . '|[\xF1-\xF3][\x80-\xBF]{3}|\xF4[\x80-\x8F][\x80-\xBF]{2})/';

    /** The bytes a run of a string's own bytes stops at: its quote, the backslash of an escape, a control character. */
    private const string ENDS_A_RUN = "\"\\\x00\x01\x02\x03\x04\x05\x06\x07\x08\x09\x0A\x0B\x0C\x0D\x0E\x0F"
        . "\x10\x11\x12\x13\x14\x15\x16\x17\x18\x19\x1A\x1B\x1C\x1D\x1E\x1F";

    private int $at = 0;

    /**
     * Each value read, in the order it starts.
     *
     * @var list<array{
     *     kind: 'null'|'bool'|'number'|'string'|'array'|'object',
     *     span: array{int, int},
     *     path: list<int|string>,
     *     key: ?Key,
     *     said: string|bool|null,
     *     children: list<int>,
     *     shadowed: bool,
     * }>
     */
    private array $slots = [];

    /**
     * Each key an earlier member of its object has: the two values, and the spans of their keys.
     *
     * @var list<array{int, int, array{int, int}, array{int, int}}>
     */
    private array $repeats = [];

    private function __construct(
        #[SensitiveParameter]
        private readonly string $text,
        private readonly int $depth,
    ) {}

    /**
     * `text` read as one JSON value.
     *
     * @throws JsonError where it is longer or deeper than `limits`, or is not JSON; a byte that is
     *                   no part of a UTF-8 character is {@see Reason::Unexpected}
     */
    public static function parse(#[SensitiveParameter] string $text, Limits $limits = new Limits()): Document
    {
        $most = $limits->mostBytes();
        if (\strlen($text) > $most) {
            throw new JsonError(Reason::TooLarge, $text, $most, $most);
        }
        $reader = new self($text, $limits->mostDepth());
        $reader->utf8();
        if (str_starts_with($text, "\u{feff}")) {
            $reader->at = 3;
        }
        $reader->value([], null, 0);
        $reader->space();
        if ($reader->at < \strlen($text)) {
            throw new JsonError(Reason::Trailing, $text, $reader->at);
        }

        return $reader->document();
    }

    /**
     * `text` written as a JSON string, quotes included, as `JSON.stringify` writes one and the
     * Rust crate writes a canonical document's: the quote, the backslash and the control
     * characters escaped, those with a short escape by it and the rest as `\u` with lower-case
     * hex, and every other character as it is. A byte that is no part of a UTF-8 character is
     * written as U+FFFD, so the string stays JSON.
     */
    public static function quoted(#[SensitiveParameter] string $text): string
    {
        return json_encode($text, self::WRITTEN);
    }

    /**
     * What `text` says, read as one JSON value: {@see Json::parse()}, then {@see Document::value()}.
     *
     * @throws JsonError as those say: {@see Reason::Repeated} where an object has a key twice
     */
    public static function read(#[SensitiveParameter] string $text, Limits $limits = new Limits()): mixed
    {
        return self::parse($text, $limits)->value();
    }

    /** @throws JsonError {@see Reason::Unexpected} at the first byte that is no part of a character */
    private function utf8(): void
    {
        if (mb_check_encoding($this->text, 'UTF-8')) {
            return;
        }
        $at = 0;
        while (preg_match(self::CHARACTER, $this->text, $found, 0, $at) === 1) {
            $at += \strlen($found[0]);
        }
        throw new JsonError(Reason::Unexpected, $this->text, $at);
    }

    private function document(): Document
    {
        foreach ($this->repeats as [$earlier]) {
            $this->slots[$earlier]['shadowed'] = true;
        }
        $this->repeats = Lists::sorted($this->repeats, static fn(
            #[SensitiveParameter]
            array $one,
            #[SensitiveParameter]
            array $other,
        ): int => $one[1] <=> $other[1]);
        // A value's node holds its children's, which start after it, so the last is made first.
        $nodes = [];
        for ($index = \count($this->slots) - 1; $index >= 0; --$index) {
            $slot = $this->slots[$index];
            $nodes[$index] = new Node(
                $slot['kind'],
                $slot['span'],
                $slot['path'],
                $slot['key'],
                $slot['said'],
                array_map(static fn(int $child): Node => $nodes[$child], $slot['children']),
                $slot['shadowed'],
            );
        }
        $duplicates = Lists::map(static fn(
            #[SensitiveParameter]
            array $repeat,
        ): array => [$repeat[2], $repeat[3]], $this->repeats);

        $values = array_map(static fn(int $index): Node => $nodes[$index], array_keys($this->slots));

        return new Document($this->text, $values, $duplicates);
    }

    private function space(): void
    {
        $this->at += strspn($this->text, " \t\n\r", $this->at);
    }

    /** What is wrong with the byte here, which is not the one JSON wants. */
    private function unexpected(): JsonError
    {
        return new JsonError(
            $this->at < \strlen($this->text) ? Reason::Unexpected : Reason::End,
            $this->text,
            $this->at,
        );
    }

    /**
     * The value here, at `path`, as the value of `key` where it is a member's, inside `open`
     * arrays and objects. The index of its slot.
     *
     * @param list<int|string> $path
     *
     * @throws JsonError
     */
    private function value(#[SensitiveParameter] array $path, ?Key $key, int $open): int
    {
        $this->space();
        $start = $this->at;
        $byte = $this->text[$this->at] ?? '';
        if ($byte === '{' || $byte === '[') {
            if ($open >= $this->depth) {
                throw new JsonError(Reason::TooDeep, $this->text, $start, $this->depth);
            }
            $slot = $this->slot($byte === '{' ? 'object' : 'array', $start, $start, $path, $key, null);
            ++$this->at;
            $byte === '{' ? $this->object($slot, $path, $open + 1) : $this->array($slot, $path, $open + 1);
            $this->slots[$slot]['span'][1] = $this->at;

            return $slot;
        }
        [$kind, $said] = match (true) {
            $byte === '"' => ['string', $this->string()],
            $byte === '-' || ctype_digit($byte) => ['number', $this->number()],
            $byte === 't' => ['bool', $this->word('true', true)],
            $byte === 'f' => ['bool', $this->word('false', false)],
            $byte === 'n' => ['null', $this->word('null', null)],
            default => throw $this->unexpected(),
        };
        return $this->slot($kind, $start, $this->at, $path, $key, $said);
    }

    /**
     * A slot for the value from `start` to `end`, which an array or an object moves once its
     * last item is read.
     *
     * @param 'null'|'bool'|'number'|'string'|'array'|'object' $kind
     * @param list<int|string> $path
     */
    private function slot(
        string $kind,
        int $start,
        int $end,
        #[SensitiveParameter]
        array $path,
        ?Key $key,
        #[SensitiveParameter]
        string|bool|null $said,
    ): int {
        $this->slots[] = [
            'kind' => $kind, 'span' => [$start, $end], 'path' => $path, 'key' => $key, 'said' => $said,
            'children' => [], 'shadowed' => false,
        ];

        return \count($this->slots) - 1;
    }

    /**
     * The members of the object `slot`, whose brace is passed.
     *
     * @param list<int|string> $path
     *
     * @throws JsonError
     */
    private function object(int $slot, #[SensitiveParameter] array $path, int $open): void
    {
        $seen = [];
        while ($this->more('}', $this->slots[$slot]['children'] === [])) {
            $this->space();
            if (($this->text[$this->at] ?? '') !== '"') {
                throw $this->unexpected();
            }
            $start = $this->at;
            $name = $this->string();
            $key = new Key($name, [$start, $this->at]);
            $this->space();
            if (($this->text[$this->at] ?? '') !== ':') {
                throw $this->unexpected();
            }
            ++$this->at;
            $child = $this->value([...$path, $name], $key, $open);
            $this->slots[$slot]['children'][] = $child;
            if (isset($seen[$name])) {
                $this->repeats[] = [$seen[$name][0], $child, $seen[$name][1], $key->span];
            }
            $seen[$name] = [$child, $key->span];
        }
    }

    /**
     * The items of the array `slot`, whose bracket is passed.
     *
     * @param list<int|string> $path
     *
     * @throws JsonError
     */
    private function array(int $slot, #[SensitiveParameter] array $path, int $open): void
    {
        while ($this->more(']', $this->slots[$slot]['children'] === [])) {
            $index = \count($this->slots[$slot]['children']);
            $this->slots[$slot]['children'][] = $this->value([...$path, $index], null, $open);
        }
    }

    /**
     * Whether another member or item follows, after the comma it passes; or not, after the
     * bracket `close` it passes. Before the first, no comma is wanted.
     *
     * @throws JsonError
     */
    private function more(#[SensitiveParameter] string $close, bool $first): bool
    {
        $this->space();
        $byte = $this->text[$this->at] ?? '';
        if ($byte === $close) {
            ++$this->at;

            return false;
        }
        if ($first) {
            return true;
        }
        if ($byte !== ',') {
            throw $this->unexpected();
        }
        ++$this->at;

        return true;
    }

    /** @throws JsonError */
    private function word(string $word, ?bool $meant): ?bool
    {
        if (substr($this->text, $this->at, \strlen($word)) !== $word) {
            throw new JsonError(Reason::Unexpected, $this->text, $this->at);
        }
        $this->at += \strlen($word);

        return $meant;
    }

    /**
     * The number here, as it is written: a sign, an integer without a leading zero, a fraction
     * and an exponent, each part with a digit at least, and no digit after it.
     *
     * @throws JsonError
     */
    private function number(): string
    {
        $start = $this->at;
        $at = $start + (($this->text[$start] ?? '') === '-' ? 1 : 0);
        $digits = strspn($this->text, '0123456789', $at);
        $at += ($this->text[$at] ?? '') === '0' ? 1 : $digits;
        $wrong = $digits === 0;
        if (($this->text[$at] ?? '') === '.') {
            $fraction = strspn($this->text, '0123456789', $at + 1);
            $wrong = $wrong || $fraction === 0;
            $at += 1 + $fraction;
        }
        if (\in_array($this->text[$at] ?? '', ['e', 'E'], true)) {
            $at += \in_array($this->text[$at + 1] ?? '', ['+', '-'], true) ? 2 : 1;
            $exponent = strspn($this->text, '0123456789', $at);
            $wrong = $wrong || $exponent === 0;
            $at += $exponent;
        }
        if ($wrong || ctype_digit($this->text[$at] ?? '')) {
            throw new JsonError(Reason::Number, $this->text, $start);
        }
        $this->at = $at;

        return substr($this->text, $start, $at - $start);
    }

    /**
     * What the string whose quote is here says.
     *
     * @throws JsonError
     */
    private function string(): string
    {
        ++$this->at;
        $said = '';
        for (;;) {
            $run = strcspn(
                $this->text,
                self::ENDS_A_RUN,
                $this->at,
            );
            $said .= substr($this->text, $this->at, $run);
            $this->at += $run;
            $byte = $this->text[$this->at] ?? '';
            if ($byte === '') {
                throw new JsonError(Reason::End, $this->text, \strlen($this->text));
            }
            if ($byte === '"') {
                ++$this->at;

                return $said;
            }
            if ($byte !== '\\') {
                throw new JsonError(Reason::Control, $this->text, $this->at);
            }
            $said .= $this->escape();
        }
    }

    /**
     * The character the escape here stands for.
     *
     * @throws JsonError
     */
    private function escape(): string
    {
        $start = $this->at;
        $kind = $this->text[$start + 1] ?? '';
        if ($kind === '') {
            throw new JsonError(Reason::End, $this->text, \strlen($this->text));
        }
        if ($kind !== 'u') {
            $this->at += 2;

            return self::ESCAPES[$kind] ?? throw new JsonError(Reason::Escape, $this->text, $start);
        }
        $code = $this->hex($start);
        if ($code >= 0xD800 && $code < 0xDC00) {
            if (substr($this->text, $start + 6, 2) !== '\u') {
                throw new JsonError(Reason::Surrogate, $this->text, $start);
            }
            $low = $this->hex($start + 6);
            if ($low < 0xDC00 || $low >= 0xE000) {
                throw new JsonError(Reason::Surrogate, $this->text, $start);
            }
            $code = 0x10000 + ($code - 0xD800) * 0x400 + ($low - 0xDC00);
            $this->at = $start + 12;
        } elseif ($code >= 0xDC00 && $code < 0xE000) {
            throw new JsonError(Reason::Surrogate, $this->text, $start);
        } else {
            $this->at = $start + 6;
        }

        return mb_chr($code, 'UTF-8');
    }

    /**
     * The four hexadecimal digits of the `\u` escape at `at`.
     *
     * @throws JsonError
     */
    private function hex(int $at): int
    {
        $digits = substr($this->text, $at + 2, 4);
        $read = strspn($digits, '0123456789abcdefABCDEF');
        if ($read < 4) {
            // The first that is no digit is past the end of the text, or a byte that is no digit.
            throw $read === \strlen($digits)
                ? new JsonError(Reason::End, $this->text, \strlen($this->text))
                : new JsonError(Reason::Escape, $this->text, $at);
        }

        return (int) hexdec($digits);
    }
}
