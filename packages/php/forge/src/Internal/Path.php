<?php

declare(strict_types=1);

namespace Lunarlight\Forge\Internal;

use Lunarlight\Bytes\Lists;
use Lunarlight\Forge\ForgeError;
use Lunarlight\Forge\Kind;
use Lunarlight\Forge\Repository;
use Lunarlight\Http\Percent;
use SensitiveParameter;

/**
 * A file's path, where each forge reads it: names joined by `/`.
 *
 * @internal
 */
final class Path
{
    /**
     * `path`, where it is a file's.
     *
     * @throws ForgeError {@see Kind::BadPath} where it is empty, longer than
     *                    {@see Repository::MOST_FILE_PATH}, starts or ends with `/`, or holds an
     *                    empty, `.` or `..` name, or a NUL
     */
    public static function checked(#[SensitiveParameter] string $path): string
    {
        $named = Lists::all(
            explode('/', $path),
            static fn(
                #[SensitiveParameter]
                string $name,
            ): bool => !\in_array($name, ['', '.', '..'], true)
                && !str_contains($name, "\0"),
        );

        return \strlen($path) > Repository::MOST_FILE_PATH || !$named ? throw new ForgeError(Kind::BadPath) : $path;
    }

    /** `path` as the path of a URL, each of its names one segment. */
    public static function segments(#[SensitiveParameter] string $path): string
    {
        $segments = [];
        foreach (explode('/', $path) as $name) {
            $segments[] = Percent::encode($name);
        }

        return implode('/', $segments);
    }
}
