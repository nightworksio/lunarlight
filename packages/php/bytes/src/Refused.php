<?php

declare(strict_types=1);

namespace Lunarlight\Bytes;

use InvalidArgumentException;
use SensitiveParameter;

/**
 * A reader's refusal of a text, by the name its kind has in every language and the sentence that
 * says why, and never the text, which may hold a credential. Each package's error extends it, with
 * the reason it names in a type of its own.
 *
 * @internal
 */
abstract class Refused extends InvalidArgumentException
{
    /** The kind's name, the same in every language. */
    public readonly string $kind;

    /** The refusal of the kind `kind`, said by `says`. */
    protected function __construct(string $kind, #[SensitiveParameter] string $says)
    {
        $this->kind = $kind;
        parent::__construct($says);
    }
}
