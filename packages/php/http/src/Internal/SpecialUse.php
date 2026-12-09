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
    /** @var ?array<string, list<string>> */
    private static ?array $sets = null;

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

    /** @return array<string, list<string>> */
    private static function sets(): array
    {
        if (self::$sets === null) {
            $text = @file_get_contents(\dirname(__DIR__, 2) . '/data/special-use.txt');
            if (!\is_string($text)) {
                throw new RuntimeException('data/special-use.txt cannot be read');
            }
            $sets = [];
            foreach (explode("\n", rtrim($text, "\n")) as $line) {
                [$set, $names] = explode(' ', $line, 2) + [1 => ''];
                $sets[$set] = explode(' ', $names);
            }
            self::$sets = $sets;
        }

        return self::$sets;
    }
}
