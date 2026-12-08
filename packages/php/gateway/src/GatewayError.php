<?php

declare(strict_types=1);

namespace Lunarlight\Gateway;

use RuntimeException;
use SensitiveParameter;

/**
 * Why a frame was not read, a frame not sent, or a session stopped.
 *
 * It holds numbers, and of what the platform said only an error code that is a short word. It
 * never holds a frame, so any of it may be printed.
 */
final class GatewayError extends RuntimeException
{
    /** @internal */
    public function __construct(
        /** Why. */
        public readonly Kind $kind,
        /** The byte of the frame where it is wrong, where a frame was read. */
        public readonly ?int $offset = null,
        /** The close code the platform ended the connection with, for {@see Kind::Closed}. */
        public readonly ?int $closeCode = null,
        /** The status the platform answered with, for {@see Kind::Refused}. */
        public readonly ?int $status = null,
        /**
         * The error code the platform named a refusal by, where it is one of the codes that refuse
         * the token: a short word, which holds nothing of what was sent.
         */
        #[SensitiveParameter]
        public readonly ?string $said = null,
        /**
         * How many milliseconds until the rate limit lets one more through, for
         * {@see Kind::Limited}, rounded up, so a caller that waits as long is let through.
         */
        public readonly ?int $wait = null,
    ) {
        parent::__construct(self::sentence($kind, $offset, $closeCode, $status, $said, $wait));
    }

    /** Why, in `snake_case`, the same in every language. */
    public function kind(): string
    {
        return $this->kind->value;
    }

    /** The kind's sentence, then what the error holds, each where it holds it. */
    private static function sentence(
        Kind $kind,
        ?int $offset,
        ?int $closeCode,
        ?int $status,
        #[SensitiveParameter]
        ?string $said,
        ?int $wait,
    ): string {
        $says = $kind->says();
        if ($offset !== null) {
            $says .= ", at byte {$offset}";
        }
        if ($closeCode !== null) {
            $says .= ", with close code {$closeCode}";
        }
        if ($status !== null) {
            $says .= ", with status {$status}";
        }
        if ($said !== null) {
            $says .= ", saying {$said}";
        }
        if ($wait !== null) {
            $says .= ", for {$wait} ms more";
        }

        return $says;
    }
}
