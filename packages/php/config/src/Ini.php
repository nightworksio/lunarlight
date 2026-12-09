<?php

declare(strict_types=1);

namespace Lunarlight\Config;

use Lunarlight\Config\Internal\Lines;
use SensitiveParameter;
use SensitiveParameterValue;

/**
 * An INI file, read and written as Qt's settings read it, without disturbing it, as the Rust crate's
 * `Ini` does.
 *
 * A line is a section where it is `[name]`, a setting where it is `key=value`, white space around
 * either part left out, and a comment where it starts with `;` or `#`. A setting before the first
 * section is in no section; a section written twice is one section, and a key set twice is read
 * where it is set last. Qt keeps a group within a group in the key, parted by `\`: `WebUI\Port` of
 * `[Preferences]`. A value written wholly between double quotes is the text inside them, `\"` read
 * as `"` and `\\` as `\`. A value is written in double quotes where it has white space at an edge
 * or holds `"`, `\`, `,`, `;` or `#`, and as it is otherwise.
 *
 * @phpstan-type Entry array{
 *     header: ?int, key: string, value: string, start: int, keyEnd: int, raw: int, rawEnd: int, end: int
 * }
 */
final class Ini
{
    private SensitiveParameterValue $text;

    /** @var list<array{name: string, end: int}> */
    private array $headers = [];

    /** @var list<Entry> */
    private array $entries = [];

    private function __construct(#[SensitiveParameter] string $text, private readonly Limits $limits)
    {
        $this->text = new SensitiveParameterValue($text);
        foreach (Lines::of($text, $limits) as [$start, $content, $end]) {
            $body = trim(substr($text, $start, $content - $start), " \t");
            if ($body === '' || $body[0] === ';' || $body[0] === '#') {
                continue;
            }
            if (\strlen($body) >= 2 && $body[0] === '[' && str_ends_with($body, ']')) {
                $this->headers[] = ['name' => trim(substr($body, 1, -1), " \t"), 'end' => $end];
                continue;
            }
            $header = $this->headers === [] ? null : \count($this->headers) - 1;
            $entry = self::entry($text, $start, $content, $end, $header);
            if ($entry !== null) {
                $this->entries[] = $entry;
            }
        }
    }

    /**
     * The INI file `text`. Nothing in it is refused: a line that is neither a section nor a setting
     * is kept as it is.
     *
     * @throws ConfigError `too_large` and `too_many_lines` for a file past `limits`
     */
    public static function read(#[SensitiveParameter] string $text, Limits $limits = new Limits()): self
    {
        return new self($text, $limits);
    }

    /** The file as it is: as it was read, with every change made since. */
    public function text(): string
    {
        /** @var string */
        return $this->text->getValue();
    }

    /** The value of `key` in `section`, or in no section where it is null, where the file sets it last. */
    public function get(?string $section, string $key): ?string
    {
        return $this->last($section, $key)['value'] ?? null;
    }

    /**
     * The name of every section, in the order the file has them, a section written twice twice.
     *
     * @return list<string>
     */
    public function sections(): array
    {
        return array_map(static fn(array $header): string => $header['name'], $this->headers);
    }

    /**
     * Every setting, in the order the file has them: its section, its key and its value there.
     *
     * @return list<array{?string, string, string}>
     */
    public function settings(): array
    {
        return array_map(
            fn(array $entry): array => [$this->sectionOf($entry), $entry['key'], $entry['value']],
            $this->entries,
        );
    }

    /**
     * Sets `key` in `section`, or in no section, to `value`. Where the key is set, its value is
     * rewritten, the white space after the `=` kept; where more than once, the last. A new key goes
     * after the last setting of the last header of its section, or straight after that header, with
     * the `=` and its spacing as the setting before it writes them; a key in no section after the
     * last such key, or before the first section; a new section at the end, after a blank line.
     *
     * @throws ConfigError `line_break` where the section, the key or the value holds a line end, `key`
     *                     for a section or a key no reader would read back, and the bounds of the
     *                     limits it was read within over the file it would make
     */
    public function set(?string $section, string $key, #[SensitiveParameter] string $value): void
    {
        if (Lines::breaks($key) || Lines::breaks($value) || ($section !== null && Lines::breaks($section))) {
            throw new ConfigError(Reason::LineBreak);
        }
        if (!self::isKey($key) || ($section !== null && !self::isName($section))) {
            throw new ConfigError(Reason::Key);
        }
        $written = self::written($value);
        $entry = $this->last($section, $key);
        $text = $this->text();
        $text = $entry === null
            ? $this->added($section, $key, $written)
            : substr($text, 0, $entry['raw']) . $written . substr($text, $entry['rawEnd']);
        $read = new self($text, $this->limits);
        [$this->text, $this->headers, $this->entries] = [$read->text, $read->headers, $read->entries];
    }

    /** Takes out the line that sets `key` in `section` last. Says whether there was one. */
    public function remove(?string $section, string $key): bool
    {
        $entry = $this->last($section, $key);
        if ($entry === null) {
            return false;
        }
        $text = $this->text();
        $start = Lines::removedFrom($text, $entry['start'], $entry['end']);
        $read = new self(substr($text, 0, $start) . substr($text, $entry['end']), $this->limits);
        [$this->text, $this->headers, $this->entries] = [$read->text, $read->headers, $read->entries];

        return true;
    }

    /** @return array{sections: int, settings: int} */
    public function __debugInfo(): array
    {
        return ['sections' => \count($this->headers), 'settings' => \count($this->entries)];
    }

    /** The text with `key` set to `written` in `section`, which does not set it. */
    private function added(?string $section, string $key, string $written): string
    {
        $text = $this->text();
        $end = Lines::end($text);
        $line = $key . $this->between($section) . $written . $end;
        $header = null;
        foreach ($this->headers as $index => $held) {
            if ($held['name'] === $section) {
                $header = $index;
            }
        }
        if ($section !== null && $header === null) {
            $gap = $text === '' || str_ends_with($text, $end . $end) ? '' : $end;
            $at = \strlen($text);
            $line = "{$gap}[{$section}]{$end}{$line}";
        } elseif ($section !== null) {
            $at = $this->headers[$header]['end'] ?? 0;
            foreach ($this->entries as $entry) {
                if ($entry['header'] === $header) {
                    $at = max($at, $entry['end']);
                }
            }
        } else {
            $at = null;
            foreach ($this->entries as $entry) {
                if ($entry['header'] === null) {
                    $at = $entry['end'];
                }
            }
            $at ??= $this->firstHeaderStart() ?? \strlen($text);
        }
        $ended = $at < \strlen($text) || $text === '' || str_ends_with($text, "\n");

        return substr($text, 0, $at) . ($ended ? '' : $end) . $line . substr($text, $at);
    }

    /** Where the first section's header line starts, where the file has one. */
    private function firstHeaderStart(): ?int
    {
        $first = $this->headers[0] ?? null;
        if ($first === null) {
            return null;
        }
        $line = rtrim(substr($this->text(), 0, $first['end']), "\r\n");
        $break = strrpos($line, "\n");

        return $break === false ? 0 : $break + 1;
    }

    /** What a new setting of `section` writes between its key and its value. */
    private function between(?string $section): string
    {
        $chosen = null;
        foreach ($this->entries as $entry) {
            if ($this->sectionOf($entry) === $section) {
                $chosen = $entry;
            }
        }
        $chosen ??= $this->entries[\count($this->entries) - 1] ?? null;

        return $chosen === null ? '=' : substr($this->text(), $chosen['keyEnd'], $chosen['raw'] - $chosen['keyEnd']);
    }

    /** @param Entry $entry */
    private function sectionOf(array $entry): ?string
    {
        return $entry['header'] === null ? null : $this->headers[$entry['header']]['name'] ?? null;
    }

    /** @return Entry|null */
    private function last(?string $section, string $key): ?array
    {
        $found = null;
        foreach ($this->entries as $entry) {
            if ($entry['key'] === $key && $this->sectionOf($entry) === $section) {
                $found = $entry;
            }
        }

        return $found;
    }

    /** @return Entry|null */
    private static function entry(string $text, int $start, int $content, int $end, ?int $header): ?array
    {
        $body = substr($text, $start, $content - $start);
        $equals = strpos($body, '=');
        if ($equals === false) {
            return null;
        }
        $before = substr($body, 0, $equals);
        $key = trim($before, " \t");
        if ($key === '') {
            return null;
        }
        $after = substr($body, $equals + 1);
        $raw = $start + $equals + 1 + \strlen($after) - \strlen(ltrim($after, " \t"));

        return [
            'header' => $header,
            'key' => $key,
            'value' => self::readValue($after),
            'start' => $start,
            'keyEnd' => $start + \strlen(rtrim($before, " \t")),
            'raw' => $raw,
            'rawEnd' => $content,
            'end' => $end,
        ];
    }

    /** What a value says: what is between its double quotes, where it is wholly between them, or its text. */
    private static function readValue(#[SensitiveParameter] string $raw): string
    {
        $text = trim($raw, " \t");
        if (preg_match('/^"((?:[^"\\\\]|\\\\.)*)"$/sD', $text, $quoted) !== 1) {
            return $text;
        }

        return (string) preg_replace('/\\\\(["\\\\])/', '$1', $quoted[1]);
    }

    /** A value as it is written: in double quotes where a reader would take it otherwise. */
    private static function written(#[SensitiveParameter] string $value): string
    {
        $quoted = preg_match('/^[ \t]|[ \t]$|["\\\\,;#]/', $value) === 1;

        return $quoted ? '"' . strtr($value, ['\\' => '\\\\', '"' => '\\"']) . '"' : $value;
    }

    /** Whether a reader reads `key` back as itself: a name with no `=`, that starts no section or comment. */
    private static function isKey(string $key): bool
    {
        return self::isName($key) && !str_contains($key, '=') && strpbrk($key[0], '[;#') === false;
    }

    /** Whether `name` is not empty and has no white space at an edge. */
    private static function isName(string $name): bool
    {
        return $name !== '' && trim($name, " \t") === $name;
    }
}
