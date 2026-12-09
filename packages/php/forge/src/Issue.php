<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Lunarlight\Forge\Internal\Read;
use Lunarlight\Json\Node;
use SensitiveParameter;

/** An issue, as any of the forges describes it. */
final readonly class Issue
{
    /** What GitHub and Forgejo write of an issue that is read. */
    private const array HUB = [
        'number', 'title', 'body', 'html_url', 'state', 'user', 'state_reason', 'closed_at', 'created_at', 'updated_at',
        'labels', 'pull_request',
    ];

    /** What GitLab writes of an issue that is read. */
    private const array LAB = [
        'iid', 'title', 'description', 'web_url', 'state', 'author', 'closed_at', 'created_at', 'updated_at', 'labels',
        'confidential',
    ];

    /** @param list<string> $labels */
    private function __construct(
        private int $number,
        private string $title,
        #[SensitiveParameter]
        private ?string $body,
        private State $state,
        private ?Account $author,
        #[SensitiveParameter]
        private array $labels,
        #[SensitiveParameter]
        private string $url,
        private Moment $created,
        private ?Moment $updated,
        private ?Moment $closed,
        private bool $confidential,
        private ?string $reason,
    ) {}

    /**
     * The issue `node` describes as `forge` writes one, or null where it is a pull request: GitHub
     * and Forgejo list pull requests among issues, and answer one asked for as an issue.
     */
    private static function read(Forge $forge, Node $node): ?self
    {
        if ($forge === Forge::GitLab) {
            $members = Read::members($node, self::LAB);
            [$number, $title, $body, $url, $state, $author, $closed, $created, $updated, $labels, $confidential] = [
                Read::number($members, 'iid'),
                Read::text($members, 'title'),
                Read::maybeText($members, 'description'),
                Read::text($members, 'web_url'),
                Read::text($members, 'state'),
                Account::maybe($forge, Read::maybe($members, 'author')),
                Read::maybeText($members, 'closed_at'),
                Read::text($members, 'created_at'),
                Read::maybeText($members, 'updated_at'),
                Read::texts($members, 'labels'),
                Read::flag($members, 'confidential'),
            ];
            $state = match ($state) {
                'opened' => State::Open,
                'closed' => State::Closed,
                default => throw Read::malformed(),
            };

            return new self(
                $number,
                $title,
                $body,
                $state,
                $author,
                $labels,
                $url,
                Read::at($created),
                Read::atAny($updated),
                Read::atAny($closed),
                $confidential,
                null,
            );
        }
        $members = Read::members($node, self::HUB);
        [$number, $title, $body, $url, $state, $author, $reason, $closed, $created, $updated, $labels] = [
            Read::number($members, 'number'),
            Read::text($members, 'title'),
            Read::maybeText($members, 'body'),
            Read::text($members, 'html_url'),
            Read::text($members, 'state'),
            Account::maybe($forge, Read::maybe($members, 'user')),
            Read::maybeText($members, 'state_reason'),
            Read::maybeText($members, 'closed_at'),
            Read::text($members, 'created_at'),
            Read::maybeText($members, 'updated_at'),
            Read::labels($members),
        ];
        if (Read::maybe($members, 'pull_request') !== null) {
            return null;
        }
        $state = match ($state) {
            'open' => State::Open,
            'closed' => State::Closed,
            default => throw Read::malformed(),
        };

        return new self(
            $number,
            $title,
            $body,
            $state,
            $author,
            $labels,
            $url,
            Read::at($created),
            Read::atAny($updated),
            Read::atAny($closed),
            false,
            $reason,
        );
    }

    /**
     * The issues one page of `forge`'s lists, pull requests left out, and how many items it lists
     * in all, pull requests among them.
     *
     * @return array{list<self>, int}
     *
     * @internal
     */
    public static function page(Forge $forge, #[SensitiveParameter] string $body): array
    {
        $items = Read::items(Read::root($body));
        $issues = [];
        foreach ($items as $item) {
            $issue = self::read($forge, $item);
            if ($issue !== null) {
                $issues[] = $issue;
            }
        }

        return [$issues, \count($items)];
    }

    /**
     * The issue `forge` answered with, or null where it is a pull request.
     *
     * @internal
     */
    public static function one(Forge $forge, #[SensitiveParameter] string $body): ?self
    {
        return self::read($forge, Read::root($body));
    }

    /**
     * Its number in the repository: GitHub's and Forgejo's `number`, GitLab's `iid`, and never
     * GitLab's `id`, which is the instance's.
     */
    public function number(): int
    {
        return $this->number;
    }

    /** Its title. */
    public function title(): string
    {
        return $this->title;
    }

    /** Its text, as its author wrote it, where it has one. */
    public function body(): ?string
    {
        return $this->body;
    }

    /** Whether it is open or closed. */
    public function state(): State
    {
        return $this->state;
    }

    /** Who opened it, where the forge names them. */
    public function author(): ?Account
    {
        return $this->author;
    }

    /** @return list<string> the names of its labels */
    public function labels(): array
    {
        return $this->labels;
    }

    /** Its web page. */
    public function url(): string
    {
        return $this->url;
    }

    /** When it was opened. */
    public function created(): Moment
    {
        return $this->created;
    }

    /** When it last changed, where the forge says. */
    public function updated(): ?Moment
    {
        return $this->updated;
    }

    /** When it was closed, where it was. */
    public function closed(): ?Moment
    {
        return $this->closed;
    }

    /**
     * Whether GitLab keeps it confidential, to those who may see it. Never on GitHub and Forgejo,
     * which have no such issue.
     */
    public function confidential(): bool
    {
        return $this->confidential;
    }

    /** Why GitHub says it is in its state, as GitHub writes it, such as `completed` or `not_planned`, where it says. */
    public function reason(): ?string
    {
        return $this->reason;
    }
}
