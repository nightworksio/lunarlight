<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use SensitiveParameter;

/** What a new pull request is opened with. Each method answers a new one. */
final readonly class NewPull
{
    /**
     * A pull request titled `title`, to merge the branch `head` into `base`, with `body` where it
     * is given, and as a draft where `draft` says. On GitHub, `head` may name another owner's fork
     * as `owner:branch`.
     */
    public function __construct(
        #[SensitiveParameter]
        public string $title,
        #[SensitiveParameter]
        public string $head,
        #[SensitiveParameter]
        public string $base,
        #[SensitiveParameter]
        public ?string $body = null,
        public bool $draft = false,
    ) {}

    /** The same pull request, with `text`. */
    public function body(#[SensitiveParameter] string $text): self
    {
        return new self($this->title, $this->head, $this->base, $text, $this->draft);
    }

    /**
     * The same pull request, opened as a draft: as GitHub takes one, and on GitLab and Forgejo
     * with its title marked `Draft: ` and `WIP: `, which is how they take one.
     */
    public function draft(): self
    {
        return new self($this->title, $this->head, $this->base, $this->body, true);
    }
}
