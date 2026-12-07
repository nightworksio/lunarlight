<?php

declare(strict_types=1);

namespace Lunarlight\Bytes;

use RuntimeException;

/**
 * PCRE gave up on a text.
 *
 * PHP's `preg_*` functions answer `null` or `false` then, which a cast reads as an empty
 * text or as nothing found: a credential that was to be taken out stays, or a text that was
 * to be kept is lost, and nothing says so. So giving up is an exception here. It carries
 * PCRE's reason and never the text.
 *
 * @internal
 */
final class PcreFailed extends RuntimeException
{
    /** PCRE gave up for `reason`, which is what `preg_last_error_msg()` said. */
    public static function because(string $reason): self
    {
        return new self('PCRE gave up on a text: ' . $reason);
    }
}
