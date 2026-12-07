<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners\Internal;

use Lunarlight\Bytes\Pcre;
use Lunarlight\Bytes\Utf8;
use SensitiveParameter;

/**
 * A GitLab pattern, as Ruby's `File.fnmatch` reads it with `FNM_PATHNAME` and `FNM_DOTMATCH`,
 * written as the glob that matches the same paths.
 *
 * The two agree on most of it: `*` and `?` stay within a segment, `**` `/` at the start of a
 * segment is any number of directories, `\` escapes, and a leading `.` is a character like any
 * other. Where Ruby reads a pattern its own way, the glob is written to match what Ruby matches:
 *
 * - `**` that is not followed by `/` is one `*`, so `/docs/**` takes only the files directly in
 *   `docs`;
 * - a class closes at its first `]`, so `[]` holds nothing and matches nothing, and `[!]` is any
 *   one character;
 * - a range whose end is below its start, `[z-a]`, takes its two ends;
 * - a class that never closes matches no path at all;
 * - a class runs past a `/`, which it never takes;
 * - a `\` before a `/` is a `/`, and a `\` that ends the pattern is nothing.
 *
 * @internal
 */
final class Fnmatch
{
    /** The characters a glob with classes and escapes reads as more than themselves, outside a class. */
    private const array SPECIAL = ['*', '?', '[', '\\'];

    /**
     * The glob GitLab's normalised `pattern` matches a path by, the path written with no `/`
     * before it; null where it matches no path.
     */
    public static function glob(#[SensitiveParameter] string $pattern): ?string
    {
        $characters = Pcre::pieces('//u', str_starts_with($pattern, '/') ? substr($pattern, 1) : $pattern);
        $glob = '';
        $at = 0;
        // Whether `at` starts a segment, where `**/` is any directories.
        $start = true;
        while (($character = $characters[$at] ?? null) !== null) {
            if ($start && self::deep($characters, $at)) {
                while (self::deep($characters, $at)) {
                    $at += 3;
                }
                $glob .= '**/';

                continue;
            }
            $start = false;
            ++$at;
            switch ($character) {
                case '/':
                    $glob .= '/';
                    $start = true;

                    break;

                case '*':
                    while (($characters[$at] ?? null) === '*') {
                        ++$at;
                    }
                    $glob .= '*';

                    break;

                case '?':
                    $glob .= '?';

                    break;

                case '\\':
                    $escaped = $characters[$at++] ?? null;
                    if ($escaped === '/') {
                        $glob .= '/';
                        $start = true;
                    } elseif ($escaped !== null) {
                        $glob .= self::literal($escaped);
                    }

                    break;

                case '[':
                    $bracket = self::bracket($characters, $at);
                    if ($bracket === null) {
                        return null;
                    }
                    [$negated, $members, $at] = $bracket;
                    $class = self::written($negated, $members);
                    if ($class === null) {
                        return null;
                    }
                    $glob .= $class;

                    break;

                default:
                    $glob .= self::literal($character);
            }
        }

        return $glob;
    }

    /**
     * Whether `**` `/` starts at `at`.
     *
     * @param list<string> $characters
     */
    private static function deep(#[SensitiveParameter] array $characters, int $at): bool
    {
        return \array_slice($characters, $at, 3) === ['*', '*', '/'];
    }

    /** `character` as a glob writes it to stand for itself. */
    private static function literal(#[SensitiveParameter] string $character): string
    {
        return \in_array($character, self::SPECIAL, true) ? "\\{$character}" : $character;
    }

    /**
     * The class `characters` hold from `at`, just after its `[`, as Ruby's `bracket` reads one:
     * `!` or `^` first negates it, its first `]` closes it, a `\` takes the character after it,
     * and `a-z` is a range unless the `-` is followed by the `]`. Whether it is negated, its
     * ranges, and where it ends; null where it never closes.
     *
     * @param list<string> $characters
     *
     * @return ?array{bool, list<array{string, string}>, int}
     */
    private static function bracket(#[SensitiveParameter] array $characters, int $at): ?array
    {
        $negated = \in_array($characters[$at] ?? null, ['!', '^'], true);
        if ($negated) {
            ++$at;
        }
        $members = [];
        while (true) {
            $character = $characters[$at] ?? null;
            if ($character === null) {
                return null;
            }
            if ($character === ']') {
                return [$negated, $members, $at + 1];
            }
            $low = self::member($characters, $at);
            if ($low === null || !isset($characters[$at])) {
                return null;
            }
            if ($characters[$at] === '-' && ($characters[$at + 1] ?? null) !== ']') {
                ++$at;
                $high = self::member($characters, $at);
                if ($high === null) {
                    return null;
                }
                $members[] = [$low, $high];
            } else {
                $members[] = [$low, $low];
            }
        }
    }

    /**
     * The member at `at`, a `\` taking the character after it, past which `at` is moved.
     *
     * @param list<string> $characters
     */
    private static function member(#[SensitiveParameter] array $characters, int &$at): ?string
    {
        if (($characters[$at] ?? null) === '\\') {
            ++$at;
        }
        $member = $characters[$at] ?? null;
        if ($member !== null) {
            ++$at;
        }

        return $member;
    }

    /**
     * The class of `members`, written as a glob reads it; null where it takes nothing, so that
     * the pattern matches no path.
     *
     * Ruby takes a character equal to either end of a range before it asks whether it lies
     * between them, so a range whose end is below its start takes its two ends. A `/` is never
     * taken, so a member that is one is left out.
     *
     * @param list<array{string, string}> $members
     */
    private static function written(bool $negated, #[SensitiveParameter] array $members): ?string
    {
        $ranges = [];
        foreach ($members as [$low, $high]) {
            if (Utf8::ord($low) <= Utf8::ord($high)) {
                $ranges[] = [$low, $high];
            } else {
                array_push($ranges, [$low, $low], [$high, $high]);
            }
        }
        $ranges = array_filter($ranges, static fn(array $range): bool => $range !== ['/', '/']);
        if ($ranges === []) {
            return $negated ? '?' : null;
        }
        $class = $negated ? '[!' : '[';
        foreach ($ranges as [$low, $high]) {
            $class .= "\\{$low}" . ($low === $high ? '' : "-\\{$high}");
        }

        return "{$class}]";
    }
}
