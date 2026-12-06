<?php

declare(strict_types=1);

namespace Lunarlight\Problem\Internal;

use SensitiveParameter;

/**
 * Where an address can carry a credential, read out of the URI syntax.
 *
 * @internal
 */
final class Address
{
    /**
     * The shortest run that reads as a key where it stands as a path segment of its own: longer
     * than any word or version a path is built from, and shorter than the keys services put
     * there.
     */
    public const int KEY_LENGTH = 20;

    /**
     * What stands before `://`, the login, and the rest of the value from its `@` on, where a
     * URL carries a login in front of its host.
     *
     * Read out of the authority alone, so an `@` in a path or a query is not mistaken for a
     * login, and at its last `@`, which is the one every client splits on.
     *
     * @return array{string, string, string}|null
     */
    public static function login(#[SensitiveParameter] string $value): ?array
    {
        [$scheme, $rest] = Text::cut($value, '://') ?? [null, ''];
        $at = self::loginEnds($rest);
        if ($scheme === null || $at === null) {
            return null;
        }

        return [$scheme, substr($rest, 0, $at), substr($rest, $at)];
    }

    /**
     * Where the login ends in what follows an address's `://`: at the `@` that closes it, or null
     * where the address carries none.
     */
    public static function loginEnds(#[SensitiveParameter] string $rest): ?int
    {
        $at = strrpos(substr($rest, 0, strcspn($rest, '/?#')), '@');

        return $at === false ? null : $at;
    }

    /**
     * What stands before `://`, the authority, the path without the `/` it opens with, and the
     * query and fragment, where the value is an address with a path.
     *
     * @return array{string, string, string, string}|null
     */
    public static function parts(#[SensitiveParameter] string $value): ?array
    {
        [$scheme, $rest] = Text::cut($value, '://') ?? [null, ''];
        $ends = strcspn($rest, '?#');
        $address = Text::cut(substr($rest, 0, $ends), '/');
        if ($scheme === null || $address === null) {
            return null;
        }

        return [$scheme, $address[0], $address[1], substr($rest, $ends)];
    }

    /** Whether a path segment reads as a key: long, of letters and digits, and carrying both. */
    public static function readsAsKey(#[SensitiveParameter] string $segment): bool
    {
        return \strlen($segment) >= self::KEY_LENGTH
            && preg_match('/^(?=[A-Za-z]*[0-9])(?=[0-9]*[A-Za-z])[A-Za-z0-9]+$/D', $segment) === 1;
    }
}
