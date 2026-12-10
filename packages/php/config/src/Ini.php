<?php

declare(strict_types=1);

namespace Lunarlight\Config;

use Lunarlight\Bytes\Lists;
use Lunarlight\Config\Internal\Lines;
use Lunarlight\Config\Internal\Qt;
use SensitiveParameter;
use SensitiveParameterValue;

/**
 * An INI file, read and written as Qt's settings read and write it, without disturbing it, as the
 * Rust crate's `Ini` does after Qt 6's `qsettings.cpp`.
 *
 * A line is a section where it starts with `[`, a setting where it has an `=` outside double quotes,
 * and a comment where it starts with `;`; a `;` outside quotes ends a line, and a `#` is no comment.
 * A value in quotes, or a line that ends with `\`, goes on over the line end. A section named
 * `General`, in any case, holds the keys in no section, and `[%General]` is the section `General`.
 * A key and a section are read as Qt reads them: `\` is the `/` that parts a group from a key, and
 * `%XX` and `%UXXXX` are characters. A value is an {@see IniValue}. A key, a section and a value are
 * written as Qt writes them.
 *
 * @phpstan-type Entry array{
 *     header: ?int, key: string, value: IniValue, start: int, keyEnd: int, raw: int, rawEnd: int, end: int
 * }
 */
final class Ini
{
    /** What Qt trims from a key and a section's name. */
    private const string BLANK = " \t\n\x0B\x0C\r";

    /**
     * The file's text, each section's header and each setting, out of every dump's reach: a dump
     * shows them by their count alone, and a file is not serialised.
     */
    private SensitiveParameterValue $held;

    private function __construct(#[SensitiveParameter] string $text, private readonly Limits $limits)
    {
        Lines::of($text, $limits);
        Lines::utf8($text, true);
        [$headers, $entries] = [[], []];
        for ($at = 0; ($line = self::logical($text, $at)) !== null;) {
            [$start, $at, $equals] = $line;
            $body = substr($text, $start, $at - $start);
            if (str_starts_with($body, '[')) {
                $close = strpos($body, ']');
                $name = $close === false ? substr($body, 1) : substr($body, 1, $close - 1);
                $headers[] = [
                    'name' => self::section(trim($name, self::BLANK)),
                    'end' => self::afterLine($text, $at),
                ];
                continue;
            }
            $header = $headers === [] ? null : \count($headers) - 1;
            $entry = $equals === null ? null : self::entry($text, $start, $at, $equals, $header);
            if ($entry !== null) {
                $entries[] = $entry;
            }
        }
        $this->held = new SensitiveParameterValue([$text, $headers, $entries]);
    }

    /**
     * The INI file `text`. Nothing in it is refused: a line that is neither a section nor a setting
     * is kept as it is.
     *
     * @throws ConfigError `too_large` and `too_many_lines` for a file past `limits`, and `not_utf8`
     *                     at the first byte of one that is not UTF-8, as no Rust string can be
     */
    public static function read(#[SensitiveParameter] string $text, Limits $limits = new Limits()): self
    {
        return new self($text, $limits);
    }

    /** The file as it is: as it was read, with every change made since. */
    public function text(): string
    {
        return $this->held()[0];
    }

    /**
     * The value of `key` in `section`, or in no section where it is null, where the file sets it
     * last. A key's groups are parted by `/`, as Qt names them: `WebUI/Port`.
     */
    public function get(#[SensitiveParameter] ?string $section, #[SensitiveParameter] string $key): ?IniValue
    {
        return $this->last($section, $key)['value'] ?? null;
    }

    /**
     * The name of every section, in the order the file has them, a section written twice twice;
     * null for `General`.
     *
     * @return list<?string>
     */
    public function sections(): array
    {
        return Lists::map(static fn(#[SensitiveParameter] array $header): ?string => $header['name'], $this->headers());
    }

    /**
     * Every setting, in the order the file has them: its section, its key and its value there.
     *
     * @return list<array{?string, string, IniValue}>
     */
    public function settings(): array
    {
        return Lists::map(
            fn(#[SensitiveParameter] array $entry): array => [$this->sectionOf($entry), $entry['key'], $entry['value']],
            $this->entries(),
        );
    }

    /**
     * Sets `key` in `section`, or in no section, to the text `value`, as {@see Ini::setValue()} sets
     * text.
     *
     * @throws ConfigError as {@see Ini::setValue()}
     */
    public function set(
        #[SensitiveParameter]
        ?string $section,
        #[SensitiveParameter]
        string $key,
        #[SensitiveParameter]
        string $value,
    ): void {
        $this->setValue($section, $key, IniValue::text($value));
    }

    /**
     * Sets `key` in `section`, or in no section, to `value`, written as Qt writes it. Where the key
     * is set, its value is rewritten, the white space after the `=` and a comment after it kept;
     * where more than once, the last. A new key goes after the last setting of the last header of
     * its section, or straight after that header, with the `=` and its spacing as the setting before
     * it writes them; a key in no section after the last such key, or before the first section; a
     * new section at the end, after a blank line.
     *
     * @throws ConfigError `key` for an empty key or section, `nested` for a list within a list,
     *                     `not_utf8` for a key, a section or a text that is not UTF-8, `unclosed`
     *                     where a line before the new key's place runs on to the end of the file,
     *                     through an open quote or a last `\`, and would take the new line as its
     *                     own, and the bounds of the limits it was read within over the file it
     *                     would make
     */
    public function setValue(
        #[SensitiveParameter]
        ?string $section,
        #[SensitiveParameter]
        string $key,
        IniValue $value,
    ): void {
        if ($key === '' || $section === '') {
            throw new ConfigError(Reason::Key);
        }
        Lines::utf8($key, false);
        Lines::utf8($section ?? '', false);
        self::utf8($value);
        $written = Qt::escaped($value) ?? throw new ConfigError(Reason::Nested);
        $entry = $this->last($section, $key);
        $text = $this->text();
        [$changed, $at] = $entry === null
            ? $this->added($section, Qt::escapedKey($key), $written)
            : [substr($text, 0, $entry['raw']) . $written . substr($text, $entry['rawEnd']), $entry['raw']];
        $read = new self($changed, $this->limits);
        // What is written reads back as what Qt reads of it, unless a line before it went on over its
        // own line end and took it in.
        $back = $read->get($section, $key);
        if ($back === null || Qt::escaped($back) !== Qt::escaped(Qt::unescaped($written))) {
            throw new ConfigError(Reason::Unclosed, $text, $this->taking($at));
        }
        $this->held = $read->held;
    }

    /** Where the line that would take in what is written at byte `at` starts: the last before it. */
    private function taking(int $at): int
    {
        $last = $at;
        $text = $this->text();
        for ($from = 0; ($line = self::logical($text, $from)) !== null && $line[0] < $at; $from = $line[1]) {
            $last = $line[0];
        }

        return $last;
    }

    /**
     * Refuses a value whose text is not UTF-8, as no Rust string can be; the bytes of a byte array
     * are any.
     *
     * @throws ConfigError `not_utf8`
     */
    private static function utf8(IniValue $value): void
    {
        if ($value->kind === 'text' || $value->kind === 'kept') {
            Lines::utf8($value->said() ?? '', false);
        }
        foreach ($value->items() as $item) {
            self::utf8($item);
        }
    }

    /** Takes out the lines that set `key` in `section` last. Says whether there were any. */
    public function remove(#[SensitiveParameter] ?string $section, #[SensitiveParameter] string $key): bool
    {
        $entry = $this->last($section, $key);
        if ($entry === null) {
            return false;
        }
        $text = $this->text();
        $start = Lines::removedFrom($text, $entry['start'], $entry['end']);
        $read = new self(substr($text, 0, $start) . substr($text, $entry['end']), $this->limits);
        $this->held = $read->held;

        return true;
    }

    /** @return array{sections: int, settings: int} */
    public function __debugInfo(): array
    {
        return ['sections' => \count($this->headers()), 'settings' => \count($this->entries())];
    }

    /**
     * What {@see Ini::$held} keeps: the text, each section's header and each setting.
     *
     * @return array{string, list<array{name: ?string, end: int}>, list<Entry>}
     */
    private function held(): array
    {
        /** @var array{string, list<array{name: ?string, end: int}>, list<Entry>} */
        return $this->held->getValue();
    }

    /**
     * Each section's header, in the order of the file: its name, null for `General`, and the byte
     * after its line.
     *
     * @return list<array{name: ?string, end: int}>
     */
    private function headers(): array
    {
        return $this->held()[1];
    }

    /**
     * Each setting, in the order of the file.
     *
     * @return list<Entry>
     */
    private function entries(): array
    {
        return $this->held()[2];
    }

    /**
     * The text with the key written `key` set to `written` in `section`, which does not set it, and
     * the byte its line goes in at.
     *
     * @return array{string, int}
     */
    private function added(
        #[SensitiveParameter]
        ?string $section,
        #[SensitiveParameter]
        string $key,
        #[SensitiveParameter]
        string $written,
    ): array {
        $text = $this->text();
        $end = Lines::end($text);
        $line = $key . $this->between($section) . $written . $end;
        $header = null;
        foreach ($this->headers() as $index => $held) {
            if ($section !== null && $held['name'] === $section) {
                $header = $index;
            }
        }
        if ($section !== null && $header === null) {
            $gap = $text === '' || str_ends_with($text, $end . $end) ? '' : $end;
            $name = Qt::escapedKey($section);
            // A section named `General`, in any case, is written after a `%`, so that it is not read
            // as the keys in no section; Qt writes `%General`, which reads back in that case alone,
            // so the name keeps the case it was given.
            $name = strcasecmp($name, 'general') === 0 ? "%{$name}" : $name;
            $at = \strlen($text);
            $line = "{$gap}[{$name}]{$end}{$line}";
        } elseif ($section !== null) {
            // The header is one of them, found above.
            // @infection-ignore-all equivalent: the header found is one of them
            $at = $this->headers()[$header]['end'] ?? 0;
            foreach ($this->entries() as $entry) {
                if ($entry['header'] === $header) {
                    $at = max($at, $entry['end']);
                }
            }
        } else {
            $at = null;
            foreach ($this->entries() as $entry) {
                if ($this->sectionOf($entry) === null) {
                    $at = $entry['end'];
                }
            }
            $at ??= $this->firstHeaderStart() ?? \strlen($text);
        }
        $ended = $at < \strlen($text) || $text === '' || str_ends_with($text, "\n");

        return [substr($text, 0, $at) . ($ended ? '' : $end) . $line . substr($text, $at), $at];
    }

    /** Where the first section's header line starts, where the file has one. */
    private function firstHeaderStart(): ?int
    {
        $first = $this->headers()[0] ?? null;
        if ($first === null) {
            return null;
        }
        $text = $this->text();
        $end = $first['end'];
        while ($end > 0 && ($text[$end - 1] === "\n" || $text[$end - 1] === "\r")) {
            --$end;
        }

        return Lines::start($text, $end);
    }

    /** What a new setting of `section` writes between its key and its value. */
    private function between(#[SensitiveParameter] ?string $section): string
    {
        $chosen = null;
        foreach ($this->entries() as $entry) {
            if ($this->sectionOf($entry) === $section) {
                $chosen = $entry;
            }
        }
        $chosen ??= $this->entries()[\count($this->entries()) - 1] ?? null;

        $between = $chosen === null
            ? '='
            : substr($this->text(), $chosen['keyEnd'], $chosen['raw'] - $chosen['keyEnd']);

        // A setting's that goes over a line end, as one after a last `\` does, is not copied.
        return Lines::breaks($between) ? '=' : $between;
    }

    /** @param Entry $entry */
    private function sectionOf(#[SensitiveParameter] array $entry): ?string
    {
        return $entry['header'] === null ? null : $this->headers()[$entry['header']]['name'] ?? null;
    }

    /** @return Entry|null */
    private function last(#[SensitiveParameter] ?string $section, #[SensitiveParameter] string $key): ?array
    {
        $found = null;
        foreach ($this->entries() as $entry) {
            if ($entry['key'] === $key && $this->sectionOf($entry) === $section) {
                $found = $entry;
            }
        }

        return $found;
    }

    /** The section a header names, as Qt reads it: null for `General`, `General` for `%General`. */
    private static function section(string $name): ?string
    {
        if (strcasecmp($name, 'general') === 0) {
            return null;
        }

        return strcasecmp($name, '%general') === 0 ? substr($name, 1) : Qt::unescapedKey($name);
    }

    /**
     * The next line of `text` from byte `at` on, as `readIniLine` reads one: where it starts, where
     * it ends, before its line end or the `;` of a comment, and its first `=` outside quotes; null
     * where the text holds no more.
     *
     * @return array{int, int, ?int}|null
     */
    private static function logical(#[SensitiveParameter] string $text, int $at): ?array
    {
        $length = \strlen($text);
        $start = $at + strspn($text, " \t\n\r\x0B\x0C", $at);
        $quoted = false;
        $equals = null;
        $index = $start;
        while ($index < $length) {
            $byte = $text[$index++];
            if ($byte === '=' && !$quoted && $equals === null) {
                $equals = $index - 1;
            } elseif ($byte === '\\') {
                // The character after a `\` is its, a line end among them, and `\r\n` and `\n\r`
                // are one line end.
                $escaped = $text[$index] ?? '';
                $index += $escaped === '' ? 0 : 1;
                $pair = $escaped . ($text[$index] ?? '');
                $index += $pair === "\n\r" || $pair === "\r\n" ? 1 : 0;
            } elseif ($byte === '"') {
                $quoted = !$quoted;
            } elseif ($byte === ';' && $index === $start + 1) {
                // A comment that starts a line takes the line, and the line after it is read in
                // its place.
                $index += strcspn($text, "\n\r", $index);
                $index += strspn($text, " \t\n\r\x0B\x0C", $index);
                $start = $index;
            } elseif (($byte === "\n" || $byte === "\r" || $byte === ';') && !$quoted) {
                // A line end ends a line outside quotes, and so does the `;` of a comment after it.
                --$index;
                break;
            }
        }

        return $index > $start ? [$start, $index, $equals] : null;
    }

    /** Where the line `end` is on ends, past its line end. */
    private static function afterLine(#[SensitiveParameter] string $text, int $end): int
    {
        $at = $end + strcspn($text, "\n\r", $end);
        if ($at >= \strlen($text)) {
            return \strlen($text);
        }

        return $at + (substr($text, $at, 2) === "\r\n" ? 2 : 1);
    }

    /** @return Entry|null */
    private static function entry(
        #[SensitiveParameter]
        string $text,
        int $start,
        int $end,
        int $equals,
        ?int $header,
    ): ?array {
        $before = substr($text, $start, $equals - $start);
        $key = trim($before, self::BLANK);
        if ($key === '') {
            return null;
        }
        $after = substr($text, $equals + 1, $end - $equals - 1);
        $raw = $equals + 1 + \strlen($after) - \strlen(ltrim($after, " \t"));

        return [
            'header' => $header,
            'key' => Qt::unescapedKey($key),
            'value' => Qt::unescaped($after),
            'start' => Lines::start($text, $start),
            'keyEnd' => $start + \strlen(rtrim($before, self::BLANK)),
            'raw' => $raw,
            'rawEnd' => max($raw, $equals + 1 + \strlen(rtrim($after, " \t"))),
            'end' => self::afterLine($text, $end),
        ];
    }
}
