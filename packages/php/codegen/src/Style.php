<?php

declare(strict_types=1);

namespace Lunarlight\Codegen;

/**
 * How a literal is written where the language leaves a choice: the quote to write where the text
 * gives no reason for the other, and whether every character beyond ASCII is written as an escape,
 * for a file that must be ASCII. By default in double quotes, with every character that needs no
 * escape written as itself, as Prettier, Black and rustfmt leave a literal. Rust has one quote for
 * a string, and writes it whatever is preferred.
 */
final readonly class Style
{
    public function __construct(
        public Quote $quote = Quote::Double,
        public bool $ascii = false,
    ) {}
}
