<?php

declare(strict_types=1);

namespace Lunarlight\Redact;

use Countable;
use JsonSerializable;
use SensitiveParameter;

/**
 * Which rule fired, and how often.
 *
 * An audit log wants to know that a credential was about to be written, and by
 * which rule it was recognised, and it must not learn the credential to say so. So
 * a report holds names and counts and has nowhere to put a value.
 *
 * A rule is named by its kind and its own name:
 *
 * - `key:client_secret`, the entry of the {@see Keys} that matched;
 * - `shape:jwt`, the {@see Shape} that matched;
 * - `known:SMTP_PASSWORD`, the name a known value was given under, or `known` where
 *   it has none;
 * - `overlong`, a line a {@see Stream} could not read whole, or a value that could
 *   not be read to its end.
 *
 * Each marker written is counted once. Where several rules matched the same text it
 * counts for the one whose match starts first, and then for a known value before a
 * shape, and an earlier rule before a later one.
 */
final class Report implements Countable, JsonSerializable
{
    /** @var array<string, positive-int> */
    private array $fired = [];

    /** How often the rule named `rule` fired, or how many markers were written in all. */
    public function count(?string $rule = null): int
    {
        return $rule === null ? array_sum($this->fired) : $this->fired[$rule] ?? 0;
    }

    /**
     * Each rule that fired and how often, in the order of their names.
     *
     * @return array<string, int>
     */
    public function toArray(): array
    {
        ksort($this->fired, SORT_STRING);

        return $this->fired;
    }

    public function jsonSerialize(): object
    {
        return (object) $this->toArray();
    }

    /** @internal */
    public function add(string $rule): void
    {
        $this->fired[$rule] = ($this->fired[$rule] ?? 0) + 1;
    }

    /**
     * Adds what another report counted: how often each rule fired.
     *
     * @internal
     *
     * @param array<string, int> $fired
     */
    public function added(#[SensitiveParameter] array $fired): void
    {
        foreach ($fired as $rule => $count) {
            if ($count > 0) {
                $this->fired[$rule] = ($this->fired[$rule] ?? 0) + $count;
            }
        }
    }
}
