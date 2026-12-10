<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

/** How much of what a forge answers is read. Each method answers new limits. */
final readonly class Limits
{
    private ?int $page;

    private int $items;

    private int $pages;

    private int $answer;

    /**
     * Limits of `page` items asked for on each page of a listing, at least one and at most
     * {@see Api::MOST_PAGE}, or the forge's own number where it is null; at most `items` of a
     * listing and `pages` of its pages read, each at least one; and at most `answer` bytes of an
     * answer read.
     */
    public function __construct(
        ?int $page = null,
        int $items = Api::MOST_ITEMS,
        int $pages = Api::MOST_PAGES,
        int $answer = Api::MOST_ANSWER_BYTES,
    ) {
        $this->page = $page === null ? null : min(max($page, 1), Api::MOST_PAGE);
        $this->items = max($items, 1);
        $this->pages = max($pages, 1);
        $this->answer = max($answer, 0);
    }

    /**
     * The same limits, asking for `items` on each page of a listing: at least one, and at most
     * {@see Api::MOST_PAGE}.
     */
    public function page(int $items): self
    {
        return new self($items, $this->items, $this->pages, $this->answer);
    }

    /** The same limits, reading at most `items` of a listing, and at least one. */
    public function items(int $items): self
    {
        return new self($this->page, $items, $this->pages, $this->answer);
    }

    /** The same limits, reading at most `pages` of a listing, and at least one. */
    public function pages(int $pages): self
    {
        return new self($this->page, $this->items, $pages, $this->answer);
    }

    /** The same limits, reading at most `bytes` of an answer. */
    public function answer(int $bytes): self
    {
        return new self($this->page, $this->items, $this->pages, $bytes);
    }

    /** How many items a page of `forge`'s asks for. */
    public function pageOn(Forge $forge): int
    {
        return $this->page ?? $forge->page();
    }

    /**
     * The most items a page of a listing asks for, where it is set; null for each forge's own
     * number, which {@see Limits::pageOn()} answers.
     */
    public function mostPage(): ?int
    {
        return $this->page;
    }

    /** The most items of a listing read. */
    public function mostItems(): int
    {
        return $this->items;
    }

    /** The most pages of a listing read. */
    public function mostPages(): int
    {
        return $this->pages;
    }

    /** The most bytes of an answer read. */
    public function mostAnswer(): int
    {
        return $this->answer;
    }
}
