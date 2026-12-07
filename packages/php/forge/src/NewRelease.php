<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use SensitiveParameter;

/** What a new release is published with. Each method answers a new one. */
final readonly class NewRelease
{
    /**
     * A release of the tag `tag`, the tag made at `target`, a branch or a commit, where it is given
     * and the tag is not there yet; named `name` and with the notes `body` where they are given;
     * and a draft or marked a pre-release where `draft` and `prerelease` say.
     */
    public function __construct(
        #[SensitiveParameter]
        public string $tag,
        #[SensitiveParameter]
        public ?string $target = null,
        #[SensitiveParameter]
        public ?string $name = null,
        #[SensitiveParameter]
        public ?string $body = null,
        public bool $draft = false,
        public bool $prerelease = false,
    ) {}

    /** The same release, its tag made at `reference`, a branch or a commit, where the tag is not there yet. */
    public function target(#[SensitiveParameter] string $reference): self
    {
        return new self($this->tag, $reference, $this->name, $this->body, $this->draft, $this->prerelease);
    }

    /** The same release, named `name`. */
    public function name(#[SensitiveParameter] string $name): self
    {
        return new self($this->tag, $this->target, $name, $this->body, $this->draft, $this->prerelease);
    }

    /** The same release, with `notes`. */
    public function body(#[SensitiveParameter] string $notes): self
    {
        return new self($this->tag, $this->target, $this->name, $notes, $this->draft, $this->prerelease);
    }

    /** The same release, as a draft. */
    public function draft(): self
    {
        return new self($this->tag, $this->target, $this->name, $this->body, true, $this->prerelease);
    }

    /** The same release, marked a pre-release. */
    public function prerelease(): self
    {
        return new self($this->tag, $this->target, $this->name, $this->body, $this->draft, true);
    }
}
