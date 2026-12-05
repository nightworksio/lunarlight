<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Internal;

use SensitiveParameter;

/**
 * What is written in place of what a document says.
 *
 * @internal
 */
interface Rewrite
{
    /** What `text` becomes: a string, without its quotes and its escapes, the name of a member, or a whole number. */
    public function text(#[SensitiveParameter] string $text): string;

    /** Whether the value `raw` goes whole, being the one of the member `name`. */
    public function takes(string $name, #[SensitiveParameter] string $raw): bool;

    /**
     * Whether `name`, standing beside a value in an object of its own, says that it is a
     * credential: `{"name": "Authorization", "value": "…"}`.
     */
    public function announces(string $name): bool;
}
