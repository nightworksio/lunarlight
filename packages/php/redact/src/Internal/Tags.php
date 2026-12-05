<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Internal;

use Lunarlight\Redact\Keys;
use SensitiveParameter;

/**
 * The elements of one line of XML that are named for a key and have not ended.
 *
 * An element is known for one by its end, because `<token>` alone is how a manual
 * writes a place for one. Nothing looks ahead for that end: where it comes, it finds
 * where its element started.
 *
 * @internal
 */
final class Tags
{
    /** @var array<int, int> */
    private array $started = [];

    /**
     * The last tag of the line so far, where an element starts with it.
     *
     * @var ?array{int, int}
     */
    private ?array $last = null;

    public function __construct(private readonly Keys $keys) {}

    /**
     * The value that ends with the tag at `at`, where it ends one.
     *
     * A look from here ends at the next tag.
     *
     * @return ?array{int, int, int}
     */
    public function read(#[SensitiveParameter] string $line, int $at): ?array
    {
        $this->last = null;
        // JSON may write the slash as `\/`.
        $slash = strspn($line, '\\/', $at + 1);
        $start = $at + 1 + $slash;
        $length = strspn($line, Scan::NAME, $start);
        if (($line[$start + $length] ?? '') === ':') {
            $start += $length + 1;
            $length = strspn($line, Scan::NAME, $start);
        }
        $key = Words::key(substr($line, $start, $length), $this->keys)[0] ?? null;
        if ($key === null) {
            return null;
        }
        if ($slash > 0) {
            $start = $this->started[$key] ?? null;
            unset($this->started[$key]);
            $value = $start !== null && Words::real($line, $start, $at)
                && strspn($line, " \t\r\n\f", $start, $at - $start) < $at - $start;

            return $value ? [$key, $start, $at] : null;
        }
        $close = $start + $length;
        $close += strcspn($line, '<>', $close);
        if (($line[$close] ?? '') === '>' && $line[$close - 1] !== '/') {
            $this->started[$key] = $close + 1;
            $this->last = [$key, $close + 1];
        }

        return null;
    }

    /**
     * What follows the last tag of `line`, where the line was cut short within a value.
     *
     * @return ?array{int, int, int}
     */
    public function unfinished(#[SensitiveParameter] string $line): ?array
    {
        if ($this->last === null) {
            return null;
        }
        [$key, $start] = $this->last;
        $end = $start + strcspn($line, Scan::WORD_END, $start);

        return $end > $start && Words::random(substr($line, $start, $end - $start)) ? [$key, $start, $end] : null;
    }
}
