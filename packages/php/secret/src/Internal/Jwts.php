<?php

declare(strict_types=1);

namespace Lunarlight\Secret\Internal;

use Lunarlight\Bytes\Pcre;
use Lunarlight\Secret\Withholder;
use SensitiveParameter;

/**
 * The JWTs of a line withheld, as {@see Withholder::JWT} tells one.
 *
 * @internal
 */
final class Jwts
{
    /** `line` with each JWT in it as `marker`, and what stands before it kept. */
    public static function withheld(#[SensitiveParameter] string $line, string $marker): string
    {
        return Pcre::replacedBy(
            '/' . Withholder::JWT . '/',
            static fn(
                #[SensitiveParameter]
                array $found,
            ): string => substr($found[0], 0, \strlen($found[0]) - \strlen($found[1])) . $marker,
            $line,
        );
    }
}
