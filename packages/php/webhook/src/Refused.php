<?php

declare(strict_types=1);

namespace Lunarlight\Webhook;

use RuntimeException;
use SensitiveParameter;
use Throwable;

/**
 * Why a delivery is refused.
 *
 * It says what is wrong in words an operator can act on, and nothing an attacker can: never
 * which byte of a signature differed, and never a value that was presented. A header is
 * named, because its name is in the vendor's documentation.
 *
 * Whoever answers the request answers every one of these the same way, such as with a 401,
 * and keeps the reason for its own log.
 */
final class Refused extends RuntimeException
{
    /** @internal */
    public function __construct(
        public readonly Reason $reason,
        /** The header or the field it is about, if it is about one. */
        public readonly ?string $what = null,
        #[SensitiveParameter]
        ?Throwable $previous = null,
    ) {
        parent::__construct($reason->message($what ?? ''), previous: $previous);
    }
}
