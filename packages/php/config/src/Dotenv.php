<?php

declare(strict_types=1);

namespace Lunarlight\Config;

use Lunarlight\Bytes\Lists;
use Lunarlight\Config\Internal\Lines;
use Lunarlight\Config\Internal\Quoted;
use SensitiveParameter;
use SensitiveParameterValue;

/**
 * An environment file, read and written as Docker Compose reads it, without disturbing it, as the
 * Rust crate's `Dotenv` does.
 *
 * An environment file is one an operator edits by hand, and its comments are the documentation of
 * the whole stack. So the file is held as the text it is: changing one value rewrites that value,
 * and every other byte stays. A line is a setting where it is `KEY=value`, with `export ` before it
 * or not, and a key of ASCII letters, digits, `_`, `.` and `-`. Every other line is kept as it is
 * and read as nothing.
 *
 * @phpstan-type Entry array{key: string, value: DotenvValue, start: int, raw: int, rawEnd: int, end: int, open: bool}
 */
final class Dotenv
{
    /**
     * The file's text and each setting, out of every dump's reach: a dump shows the settings by
     * their count alone, and a file is not serialised.
     */
    private SensitiveParameterValue $held;

    private function __construct(#[SensitiveParameter] string $text, private readonly Limits $limits)
    {
        $lines = Lines::of($text, $limits);
        $entries = [];
        for ($next = 0; $next < \count($lines);) {
            $line = $lines[$next++];
            $entry = self::entry($text, $lines, $line, $next);
            if ($entry !== null) {
                $entries[] = $entry;
            }
        }
        $this->held = new SensitiveParameterValue([$text, $entries]);
    }

    /**
     * The environment file `text`. Nothing in it is refused: a line that is not a setting is kept as
     * it is.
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
        return $this->held()[0];
    }

    /** The value of `key`, where the file sets it last, as Compose reads it. */
    public function get(#[SensitiveParameter] string $key): ?DotenvValue
    {
        return $this->last($key)['value'] ?? null;
    }

    /**
     * Every key the file sets, in the order it sets them, a key set twice twice.
     *
     * @return list<string>
     */
    public function keys(): array
    {
        return Lists::map(static fn(#[SensitiveParameter] array $entry): string => $entry['key'], $this->entries());
    }

    /**
     * Every setting, in the order the file has them: each key with the value it is set to there.
     *
     * @return list<array{string, DotenvValue}>
     */
    public function settings(): array
    {
        return Lists::map(static fn(
            #[SensitiveParameter]
            array $entry,
        ): array => [$entry['key'], $entry['value']], $this->entries());
    }

    /**
     * Sets `key` to `value`, written so that Compose reads back exactly `value` and expands nothing
     * in it. Where the key is set, what follows its `=` is rewritten but for the white space straight
     * after it; where it is set more than once, the last. A new key is added at the end, with the
     * file's line end.
     *
     * @throws ConfigError `key` for a key Compose would not read, `unclosed` where a setting before it
     *                     opens a quote nothing closes, which the value written would close, and the
     *                     bounds of the limits it was read within over the file it would make
     */
    public function set(#[SensitiveParameter] string $key, #[SensitiveParameter] string $value): void
    {
        if (!self::isKey($key)) {
            throw new ConfigError(Reason::Key);
        }
        $text = $this->text();
        $written = Quoted::written($value);
        $entry = $this->last($key);
        if ($entry !== null) {
            $text = substr($text, 0, $entry['raw']) . $written . substr($text, $entry['rawEnd']);
        } else {
            $end = Lines::end($text);
            $first = $text === '' || str_ends_with($text, "\n") ? '' : $end;
            $text .= "{$first}{$key}={$written}{$end}";
        }
        $read = new self($text, $this->limits);
        // A quote an earlier setting leaves open, which Compose refuses, would close at a quote the
        // value is written in: that setting would read otherwise, and so would every one after it.
        // Where the earlier setting is of the same key, it takes the value's line into its own, and
        // the value does not read back.
        if ($read->get($key)?->text() !== $value || $read->others($key) !== $this->others($key)) {
            $at = 0;
            // The setting that opens a quote nothing closes, and not one whose value, read, starts
            // with a quote, as `K="'"` does.
            foreach ($this->entries() as $held) {
                if ($held['open']) {
                    $at = $held['start'];
                    break;
                }
            }
            throw new ConfigError(Reason::Unclosed, $this->text(), $at);
        }
        $this->held = $read->held;
    }

    /**
     * Every setting but the last of `key`, the one {@see Dotenv::set()} writes, in order, each its
     * key, its value and whether it refers: one of `key` before it is another setting, which stays
     * as it is.
     *
     * @return list<array{string, string, bool}>
     */
    private function others(#[SensitiveParameter] string $key): array
    {
        $last = null;
        foreach ($this->entries() as $at => $entry) {
            if ($entry['key'] === $key) {
                $last = $at;
            }
        }
        $others = [];
        foreach ($this->entries() as $at => $entry) {
            if ($at !== $last) {
                $others[] = [$entry['key'], $entry['value']->text(), $entry['value']->refers];
            }
        }

        return $others;
    }

    /** Takes out the lines that set `key` last, and keeps the lines around them. Says whether there were any. */
    public function remove(#[SensitiveParameter] string $key): bool
    {
        $entry = $this->last($key);
        if ($entry === null) {
            return false;
        }
        $text = $this->text();
        $start = Lines::removedFrom($text, $entry['start'], $entry['end']);
        $read = new self(substr($text, 0, $start) . substr($text, $entry['end']), $this->limits);
        $this->held = $read->held;

        return true;
    }

    /** @return array{settings: int} */
    public function __debugInfo(): array
    {
        return ['settings' => \count($this->entries())];
    }

    /**
     * What {@see Dotenv::$held} keeps: the text and each setting.
     *
     * @return array{string, list<Entry>}
     */
    private function held(): array
    {
        /** @var array{string, list<Entry>} */
        return $this->held->getValue();
    }

    /**
     * Each setting, in the order of the file.
     *
     * @return list<Entry>
     */
    private function entries(): array
    {
        return $this->held()[1];
    }

    /** @return Entry|null */
    private function last(#[SensitiveParameter] string $key): ?array
    {
        $found = null;
        foreach ($this->entries() as $entry) {
            if ($entry['key'] === $key) {
                $found = $entry;
            }
        }

        return $found;
    }

    /** Whether `key` is one Compose reads as a key: ASCII letters, digits, `_`, `.` and `-`, at least one. */
    private static function isKey(#[SensitiveParameter] string $key): bool
    {
        return preg_match('/^[A-Za-z0-9_.\-]+$/D', $key) === 1;
    }

    /**
     * The setting the line holds, where it holds one. A value in quotes that go on past the line
     * takes the lines up to the one that closes them, and `next` moves past them.
     *
     * @param list<array{int, int, int}> $lines
     * @param array{int, int, int} $line
     *
     * @return Entry|null
     */
    private static function entry(
        #[SensitiveParameter]
        string $text,
        #[SensitiveParameter]
        array $lines,
        #[SensitiveParameter]
        array $line,
        int &$next,
    ): ?array {
        [$start, $content, $end] = $line;
        $body = substr($text, $start, $content - $start);
        // A blank line has no `=`, and a comment's key starts with `#`, which no key does, so neither
        // is a setting.
        $equals = strpos($body, '=');
        if ($equals === false) {
            return null;
        }
        $key = trim(substr($body, 0, $equals), " \t");
        if (preg_match('/^export[ \t]/', $key) === 1) {
            $key = ltrim(substr($key, 6), " \t");
        }
        if (!self::isKey($key)) {
            return null;
        }
        $raw = $start + $equals + 1;
        $after = substr($text, $raw, $content - $raw);
        $valueAt = $raw + \strlen($after) - \strlen(ltrim($after, " \t"));
        $closed = Quoted::closed($text, $valueAt);
        if ($closed === null) {
            $value = Quoted::unquoted($after);

            return [
                'key' => $key,
                'value' => $value,
                'start' => $start,
                'raw' => $valueAt,
                'rawEnd' => $content,
                'end' => $end,
                // A value that starts with a quote and is not closed opens one.
                'open' => \in_array($text[$valueAt] ?? '', ['"', "'"], true),
            ];
        }
        [$value, $closing] = $closed;
        // The lines up to the one the closing quote is on are the setting's too.
        while ($end <= $closing && isset($lines[$next])) {
            [, $content, $end] = $lines[$next++];
        }

        return [
            'key' => $key,
            'value' => $value,
            'start' => $start,
            'raw' => $valueAt,
            'rawEnd' => $content,
            'end' => $end,
            'open' => false,
        ];
    }
}
