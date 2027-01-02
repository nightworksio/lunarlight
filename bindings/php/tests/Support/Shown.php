<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

/**
 * A text an object was made with and shows on purpose, as a plain value it is read by: a row of
 * `<Component>PrintsNothingTest` names it where its class takes no credential, so that a class that
 * shows its text is told from one nobody handed a credential.
 */
final readonly class Shown
{
    public function __construct(public string $text)
    {
    }
}
