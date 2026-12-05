<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Internal;

use SensitiveParameter;

/**
 * A URL as a cassette holds it.
 *
 * @internal
 */
final class Address
{
    /** `url` without a login, which is a credential, and without a fragment, which is not sent. */
    public static function of(#[SensitiveParameter] string $url): string
    {
        $url = explode('#', $url, 2)[0];
        $scheme = strpos($url, '://');
        if ($scheme === false) {
            return $url;
        }
        $rest = substr($url, $scheme + 3);
        $ends = strcspn($rest, '/?');
        $host = substr($rest, 0, $ends);
        $login = strrpos($host, '@');

        return substr($url, 0, $scheme) . '://' . ($login === false ? $host : substr($host, $login + 1))
            . substr($rest, $ends);
    }
}
