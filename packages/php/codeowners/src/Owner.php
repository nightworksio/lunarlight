<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners;

use SensitiveParameter;
use Stringable;

/**
 * An owner a CODEOWNERS line names, as its forge writes it.
 *
 * What an owner is depends on the forge: `@name` is a person on GitHub and Forgejo, and on
 * GitLab a person or a top-level group, which the file alone does not tell apart. Its kind says
 * only what the file says. Whether the owner exists, and may own anything, is the forge's to say:
 * a forge leaves out an owner it does not know, and this reader cannot ask.
 */
final readonly class Owner implements Stringable
{
    /** @internal */
    public function __construct(
        private OwnerKind $is,
        #[SensitiveParameter]
        private string $written,
    ) {}

    /** What the file says it is. */
    public function is(): OwnerKind
    {
        return $this->is;
    }

    /** Its kind in `snake_case`: `user`, `team`, `group`, `name`, `email` or `role`, what a vector writes. */
    public function kind(): string
    {
        return $this->is->value;
    }

    /**
     * The owner as its forge writes it: `@octocat`, `@org/team`, `docs@example.com`,
     * `@@maintainer`. A Forgejo owner written without its `@` gains one, as Forgejo reads it
     * either way.
     */
    public function text(): string
    {
        return $this->written;
    }

    /** Whether `other` is the same owner: of the same kind, and written the same. */
    public function equals(self $other): bool
    {
        return $this->is === $other->is && $this->written === $other->written;
    }

    public function __toString(): string
    {
        return $this->written;
    }
}
