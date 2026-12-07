<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use SensitiveParameter;

/** What a new issue is opened with. Each method answers a new one. */
final readonly class NewIssue
{
    /**
     * An issue titled `title`, with `body` where it is given, labelled by the names `labels` or,
     * on Forgejo, by the ids `labelIds`.
     *
     * @param list<string> $labels
     * @param list<int> $labelIds
     */
    public function __construct(
        #[SensitiveParameter]
        public string $title,
        #[SensitiveParameter]
        public ?string $body = null,
        #[SensitiveParameter]
        public array $labels = [],
        #[SensitiveParameter]
        public array $labelIds = [],
    ) {}

    /** The same issue, with `text`. */
    public function body(#[SensitiveParameter] string $text): self
    {
        return new self($this->title, $text, $this->labels, $this->labelIds);
    }

    /**
     * The same issue, labelled with each of `names`.
     *
     * @param iterable<string> $names
     */
    public function labels(#[SensitiveParameter] iterable $names): self
    {
        return new self($this->title, $this->body, array_values([...$names]), $this->labelIds);
    }

    /**
     * The same issue, labelled with each of the labels `ids` names, as Forgejo's API takes them: a
     * label is named there by its id, which its labels' listing gives, and not by its name.
     *
     * @param iterable<int> $ids
     */
    public function labelIds(#[SensitiveParameter] iterable $ids): self
    {
        return new self($this->title, $this->body, $this->labels, array_values([...$ids]));
    }
}
