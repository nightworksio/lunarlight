<?php

declare(strict_types=1);

namespace Lunarlight\Http\Internal;

use RuntimeException;
use SensitiveParameter;

/**
 * The special-use names of `data/special-use.txt`, whose README says what each line holds, and
 * whether a name is one or under one.
 *
 * A file that cannot be read is an error, never an empty list: read as empty, every name would be
 * one on the internet.
 *
 * @internal
 */
final class SpecialUse
{
    /** @var array<string, array<string, list<string>>> */
    private static array $sets = [];

    /**
     * The longest name of the sets `sets` that `name` is or is under, in lower case, or null.
     *
     * @param list<string> $sets
     */
    public static function listed(
        #[SensitiveParameter]
        string $name,
        #[SensitiveParameter]
        array $sets,
    ): ?string {
        $name = str_ends_with($name, '.') ? substr($name, 0, -1) : $name;
        $found = null;
        foreach ($sets as $set) {
            foreach (self::sets()[$set] ?? [] as $listed) {
                // The longest is asked for, as the crate asks, though no name of the data is under
                // another, so a name is under one of them at most.
                // @infection-ignore-all equivalent: no name of the data is under another
                if (self::under($name, $listed) && \strlen($listed) > \strlen($found ?? '')) {
                    $found = $listed;
                }
            }
        }

        return $found;
    }

    /** Whether `name` is `listed` or a name under it, without regard to ASCII case. */
    private static function under(
        #[SensitiveParameter]
        string $name,
        #[SensitiveParameter]
        string $listed,
    ): bool {
        $start = \strlen($name) - \strlen($listed);

        return $start >= 0
            && strcasecmp(substr($name, $start), $listed) === 0
            && ($start === 0 || $name[$start - 1] === '.');
    }

    /**
     * The sets of names in `data/{file}`, by the name of each. A name with a `/` in it is refused,
     * so that nothing outside `data/` is read.
     *
     * @return array<string, list<string>>
     */
    public static function sets(string $file = 'special-use.txt'): array
    {
        if (str_contains($file, '/')) {
            throw new RuntimeException("{$file} names no file of data/");
        }
        if (!isset(self::$sets[$file])) {
            $text = @file_get_contents(\dirname(__DIR__, 2) . "/data/{$file}");
            if (!\is_string($text)) {
                throw new RuntimeException("data/{$file} cannot be read");
            }
            $sets = [];
            foreach (explode("\n", rtrim($text, "\n")) as $line) {
                // Each line is a set's name, a space and its names: the head's too.
                [$set, $names] = explode(' ', $line, 2);
                $sets[$set] = explode(' ', $names);
            }
            self::$sets[$file] = $sets;
        }

        return self::$sets[$file];
    }
}
