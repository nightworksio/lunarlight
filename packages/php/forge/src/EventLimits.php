<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

/** How much of a webhook delivery is read. Each method answers new limits. */
final readonly class EventLimits
{
    /**
     * The most bytes of a delivery's body read, where the caller sets no other: GitHub delivers no
     * payload larger than 25 MB, and the other forges send less.
     */
    public const int MOST_EVENT_BYTES = 25 << 20;

    /**
     * The most commits of a push read, where the caller sets no other: the most a GitHub push event
     * lists, which is the most any forge lists.
     */
    public const int MOST_PUSHED = 2_048;

    /**
     * The most commits GitHub lists in a push, where the caller sets no other: "The array includes a
     * maximum of 2048 commits", as GitHub's documentation of the `push` event says
     * (https://docs.github.com/en/webhooks/webhook-events-and-payloads#push). GitHub says nothing of
     * how many were pushed, so a push that lists this many may have been cut short. The 20 its REST
     * API's timeline of events lists is that API's, not a delivery's.
     */
    public const int GITHUB_PUSHED = 2_048;

    private int $bytes;

    private int $commits;

    private int $githubPushed;

    /**
     * Limits of `bytes` of a body, and `commits` of a push's commits, at least one, a GitHub push of
     * `githubPushed` commits, at least one, taken as cut short.
     */
    public function __construct(
        int $bytes = self::MOST_EVENT_BYTES,
        int $commits = self::MOST_PUSHED,
        int $githubPushed = self::GITHUB_PUSHED,
    ) {
        $this->bytes = max($bytes, 0);
        $this->commits = max($commits, 1);
        $this->githubPushed = max($githubPushed, 1);
    }

    /** The same limits, reading at most `bytes` of a body. */
    public function bytes(int $bytes): self
    {
        return new self($bytes, $this->commits, $this->githubPushed);
    }

    /**
     * The same limits, reading at most `commits` of a push's commits, and at least one. A push that
     * lists more is cut short.
     */
    public function commits(int $commits): self
    {
        return new self($this->bytes, $commits, $this->githubPushed);
    }

    /** The same limits, taking a GitHub push that lists `commits` or more as cut short, at least one. */
    public function githubPushed(int $commits): self
    {
        return new self($this->bytes, $this->commits, $commits);
    }

    /** The most bytes of a body read. */
    public function mostBytes(): int
    {
        return $this->bytes;
    }

    /** The most commits of a push read. */
    public function mostCommits(): int
    {
        return $this->commits;
    }

    /** How many commits a GitHub push lists at most. */
    public function mostGithubPushed(): int
    {
        return $this->githubPushed;
    }
}
