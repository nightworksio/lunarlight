<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use SensitiveParameter;

/**
 * What a write names to replace or remove a file, as its forge compares it: the file's blob sha on
 * GitHub and Forgejo; on GitLab the last commit that changed it, which GitLab's writes compare in
 * place of a blob sha.
 */
final readonly class Revision
{
    /** The revision `text`, as a {@see File} read gave it or a caller kept it. */
    public function __construct(#[SensitiveParameter] private string $text) {}

    /** Its text. */
    public function asStr(): string
    {
        return $this->text;
    }
}
