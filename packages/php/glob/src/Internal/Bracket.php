<?php

declare(strict_types=1);

namespace Lunarlight\Glob\Internal;

use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\Utf8;
use SensitiveParameter;

/**
 * A class, `[a-z]` or `[!.]`: the characters it is written with, each a range, and whether it
 * takes those or every other.
 *
 * @internal
 */
final readonly class Bracket
{
    /** @param list<array{int, int}> $ranges each a lowest and a highest code point */
    private function __construct(
        private bool $negated,
        #[SensitiveParameter]
        private array $ranges,
    ) {}

    /**
     * The class `characters` hold from `at`, just after its `[`, up to its `]`, and where the
     * characters after it start; null where it never closes.
     *
     * @param list<string> $characters
     *
     * @return ?array{self, int}
     */
    public static function read(#[SensitiveParameter] array $characters, int $at, bool $escapes): ?array
    {
        $negated = \in_array($characters[$at] ?? null, ['!', '^'], true);
        if ($negated) {
            ++$at;
        }
        $ranges = [];
        $first = true;
        while (true) {
            $written = $characters[$at++] ?? null;
            if ($written === null) {
                return null;
            }
            if ($written === ']' && !$first) {
                return [new self($negated, $ranges), $at];
            }
            $first = false;
            $low = self::escaped($written, $characters, $at, $escapes);
            if ($low === null) {
                return null;
            }
            $high = $low;
            $end = $characters[$at + 1] ?? null;
            if (($characters[$at] ?? null) === '-' && $end !== null && $end !== ']') {
                $ahead = $at + 2;
                $high = self::escaped($end, $characters, $ahead, $escapes);
                if ($high === null) {
                    return null;
                }
                $at = $ahead;
            }
            $ranges[] = [Utf8::ord($low), Utf8::ord($high)];
        }
    }

    /** Whether it takes `character`, one character of UTF-8: never a `/`. */
    public function takes(#[SensitiveParameter] string $character): bool
    {
        $point = Utf8::ord($character);
        $member = Lists::any($this->ranges, static fn(
            #[SensitiveParameter]
            array $range,
        ): bool => $range[0] <= $point && $point <= $range[1]);

        return $character !== '/' && $member !== $this->negated;
    }

    /**
     * The character `written` stands for in a class: where it is an escape, the one after it,
     * at `at` of `characters`, past which `at` is moved; null where there is none.
     *
     * @param list<string> $characters
     */
    private static function escaped(
        #[SensitiveParameter]
        string $written,
        #[SensitiveParameter]
        array $characters,
        int &$at,
        bool $escapes,
    ): ?string {
        if (!$escapes || $written !== '\\') {
            return $written;
        }

        return $characters[$at++] ?? null;
    }
}
