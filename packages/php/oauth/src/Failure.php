<?php

declare(strict_types=1);

namespace Lunarlight\OAuth;

use Lunarlight\Secret\Withholder;
use RuntimeException;
use SensitiveParameter;
use Throwable;

/**
 * Why a request cannot be written, or an answer gives nothing to use.
 *
 * A refusal carries what the service named it by, and nothing it said about it: an
 * `error_description` is free text, and a service that repeats what it was sent repeats a
 * credential. The error code is kept only where it is a short word of lower-case letters and `_`,
 * as every code OAuth registers is.
 */
final class Failure extends RuntimeException
{
    /** Its reason's name, in `snake_case`: the word a vector expects, the same in every language. */
    public readonly string $kind;

    /** @internal */
    public function __construct(
        public readonly Reason $reason,
        /** The status the service answered with, where it answered. */
        public readonly ?int $status = null,
        /**
         * The error code a refusal named, such as `invalid_grant`, where it named one OAuth's way.
         * It is not `code`, which every exception has as a number of its own.
         */
        #[SensitiveParameter]
        public readonly ?string $errorCode = null,
        /** The first number of the `error_codes` some services add to a refusal, where there is one. */
        public readonly ?int $number = null,
        /** How long a busy service asked to be left alone, in seconds, where it said. */
        public readonly ?float $retryAfter = null,
        /**
         * Why the signer did not sign, where it did not: the kind of {@see Unsigned} it threw,
         * `wrong_key`, `refused` or `unsupported`, or null for anything else it threw.
         */
        #[SensitiveParameter]
        public readonly ?string $crypto = null,
        #[SensitiveParameter]
        ?Throwable $previous = null,
    ) {
        $this->kind = $reason->value;
        parent::__construct(self::said($reason, $status, $errorCode, $number, $retryAfter, $previous), previous: $previous);
    }

    /**
     * That the signer did not sign, because it threw `thrown`.
     *
     * A signer that reaches a key store quotes what it connects with, so its words are kept
     * without the credentials in them, as the exception before this one, and the exception itself
     * with its trace is not kept.
     *
     * @internal
     */
    public static function unsigned(#[SensitiveParameter] Throwable $thrown): self
    {
        $said = Withholder::standard()->withheldText($thrown::class . ': ' . $thrown->getMessage());

        return new self(
            Reason::Unsigned,
            crypto: $thrown instanceof Unsigned ? $thrown->kind : null,
            previous: new RuntimeException($said),
        );
    }

    private static function said(
        Reason $reason,
        ?int $status,
        ?string $code,
        ?int $number,
        ?float $wait,
        #[SensitiveParameter]
        ?Throwable $previous,
    ): string {
        $said = $reason->says();
        $named = array_filter(
            [$code, $number === null ? null : ($code === null ? (string) $number : "({$number})")],
            static fn(?string $part): bool => $part !== null,
        );
        $said .= $named === [] ? '' : ': ' . implode(' ', $named);
        $said .= $status === null ? '' : ", status {$status}";
        $said .= $wait === null ? '' : ', for ' . (int) $wait . 's';

        return $previous === null ? $said : "{$said}: {$previous->getMessage()}";
    }
}
