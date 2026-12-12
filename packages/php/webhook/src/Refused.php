<?php

declare(strict_types=1);

namespace Lunarlight\Webhook;

use Lunarlight\Secret\Withholder;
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
        /**
         * The header or the field it is about, if it is about one; or, for a refusal that was not
         * kept, what the store said, without the credentials in it.
         */
        public readonly ?string $what = null,
        /**
         * Which of the delivery's times is not accepted, where it is refused for one and that is
         * told: the package's own code does not tell them apart, and leaves it null.
         */
        public readonly ?Timing $timing = null,
        #[SensitiveParameter]
        ?Throwable $previous = null,
    ) {
        parent::__construct($reason->message($what ?? '', $timing), previous: $previous);
    }

    /**
     * That whether a delivery was accepted before could not be kept, because the store `failed`.
     *
     * A store's own error quotes what it connects with, a database's address with its password
     * among them, and whatever prints an exception prints the ones before it. So what the store
     * said is kept as the Rust crate keeps it: its class and its words, without the credentials
     * in them, said after the refusal's own sentence and kept as the exception before this one.
     * The store's exception itself, with its trace and whatever came before it, is not kept.
     *
     * @internal
     */
    public static function unkept(#[SensitiveParameter] Throwable $failed): self
    {
        $said = Withholder::standard()->withheldText($failed::class . ': ' . $failed->getMessage());

        return new self(Reason::Unkept, $said, previous: new RuntimeException($said));
    }
}
