<?php

declare(strict_types=1);

namespace Lunarlight\Cassette;

use Lunarlight\Bytes\Lists;
use RuntimeException;
use SensitiveParameter;

/**
 * Why a recording is not handed over: a credential is still in it, or it is nothing a reader
 * takes. It says where, and never what.
 */
final class Refused extends RuntimeException
{
    /** @param list<string> $places */
    private function __construct(
        /** The kind of the refusal, the same in every language: `leak` or `format`. */
        public readonly string $kind,
        string $message,
        /** Each place that still holds a credential, as a sentence. */
        #[SensitiveParameter]
        public readonly array $places = [],
        ?ReadError $previous = null,
    ) {
        parent::__construct($message, previous: $previous);
    }

    /**
     * A refusal for the credentials still in each of `places`.
     *
     * @param list<string> $places
     */
    public static function leak(#[SensitiveParameter] array $places): self
    {
        $listed = implode('', Lists::map(static fn(
            #[SensitiveParameter]
            string $place,
        ): string => "\n- {$place}", $places));

        return new self('leak', "the cassette would hold a credential:{$listed}", $places);
    }

    /** A refusal of what could not be written as a reader takes it. */
    public static function format(ReadError $error): self
    {
        return new self('format', $error->getMessage(), previous: $error);
    }
}
