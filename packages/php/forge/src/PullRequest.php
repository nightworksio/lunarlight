<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Lunarlight\Bytes\Lists;
use Lunarlight\Forge\Internal\Read;
use Lunarlight\Json\Node;
use SensitiveParameter;

/** A pull request, or a GitLab merge request, as any of the forges describes it. */
final readonly class PullRequest
{
    /**
     * What Forgejo's and Gitea's title of a work in progress starts with, in any case, which is how
     * they mark a draft.
     */
    private const array FORGEJO_DRAFTS = ['WIP:', '[WIP]'];

    /** What GitHub and Forgejo write of a pull request that is read. */
    private const array HUB = [
        'number', 'title', 'body', 'html_url', 'state', 'user', 'draft', 'merged', 'merged_at', 'merged_by',
        'closed_at', 'created_at', 'updated_at', 'base', 'head', 'labels',
    ];

    /** What GitLab writes of a merge request that is read. */
    private const array LAB = [
        'iid', 'title', 'description', 'web_url', 'state', 'author', 'draft', 'work_in_progress', 'merge_user',
        'merged_by', 'merged_at', 'closed_at', 'created_at', 'updated_at', 'source_branch', 'target_branch', 'sha',
        'labels',
    ];

    /**
     * @param list<string> $labels
     *
     * @internal
     */
    public function __construct(
        private int $number,
        private string $title,
        #[SensitiveParameter]
        private ?string $body,
        private State $state,
        private bool $draft,
        private ?Account $author,
        #[SensitiveParameter]
        private ?string $base,
        #[SensitiveParameter]
        private ?string $head,
        #[SensitiveParameter]
        private ?string $headSha,
        private ?Account $mergedBy,
        #[SensitiveParameter]
        private array $labels,
        #[SensitiveParameter]
        private string $url,
        private Moment $created,
        private ?Moment $updated,
        private ?Moment $merged,
        private ?Moment $closed,
    ) {}

    /**
     * The pull request `node` describes, as `forge` writes one.
     *
     * @internal
     */
    public static function read(Forge $forge, Node $node): self
    {
        return $forge === Forge::GitLab ? self::lab($node) : self::hub($forge, $node);
    }

    /**
     * The pull requests one page of `forge`'s lists, and how many it lists.
     *
     * @return array{list<self>, int}
     *
     * @internal
     */
    public static function page(Forge $forge, #[SensitiveParameter] string $body): array
    {
        $read = [];
        foreach (Read::items(Read::root($body)) as $item) {
            $read[] = self::read($forge, $item);
        }

        return [$read, \count($read)];
    }

    /**
     * The pull request `forge` answered with.
     *
     * @internal
     */
    public static function one(Forge $forge, #[SensitiveParameter] string $body): self
    {
        return self::read($forge, Read::root($body));
    }

    /** Its number in the repository: GitHub's and Forgejo's `number`, GitLab's `iid`. */
    public function number(): int
    {
        return $this->number;
    }

    /** Its title. */
    public function title(): string
    {
        return $this->title;
    }

    /** Its text, where it has one. */
    public function body(): ?string
    {
        return $this->body;
    }

    /** Whether it is open, closed, or merged. */
    public function state(): State
    {
        return $this->state;
    }

    /**
     * Whether it is a draft: as GitHub and GitLab say, and on Forgejo also where its title marks it
     * a work in progress.
     */
    public function draft(): bool
    {
        return $this->draft;
    }

    /** Who opened it, where the forge names them. */
    public function author(): ?Account
    {
        return $this->author;
    }

    /** The branch it is to be merged into. */
    public function base(): ?string
    {
        return $this->base;
    }

    /** The branch it brings. */
    public function head(): ?string
    {
        return $this->head;
    }

    /** The commit at the tip of the branch it brings. */
    public function headSha(): ?string
    {
        return $this->headSha;
    }

    /** Who merged it, where the forge names them. */
    public function mergedBy(): ?Account
    {
        return $this->mergedBy;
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

    /** When it was merged, where it was. */
    public function merged(): ?Moment
    {
        return $this->merged;
    }

    /** When it was closed, where it was; a merged one too, on the forges that say. */
    public function closed(): ?Moment
    {
        return $this->closed;
    }

    private static function hub(Forge $forge, Node $node): self
    {
        $members = Read::members($node, self::HUB);
        $base = self::branch(Read::maybe($members, 'base'));
        $head = self::branch(Read::maybe($members, 'head'));
        [
            $number,
            $title,
            $body,
            $url,
            $state,
            $author,
            $draft,
            $merged,
            $mergedAt,
            $mergedBy,
            $closed,
            $created,
            $updated,
            $labels,
        ] = [
            Read::number($members, 'number'),
            Read::text($members, 'title'),
            Read::maybeText($members, 'body'),
            Read::text($members, 'html_url'),
            Read::text($members, 'state'),
            Account::maybe($forge, Read::maybe($members, 'user')),
            Read::flag($members, 'draft'),
            Read::flag($members, 'merged'),
            Read::maybeText($members, 'merged_at'),
            Account::maybe($forge, Read::maybe($members, 'merged_by')),
            Read::maybeText($members, 'closed_at'),
            Read::text($members, 'created_at'),
            Read::maybeText($members, 'updated_at'),
            Read::labels($members),
        ];
        // GitHub's listing says no `merged`, only when it was merged.
        $merged = $merged || $mergedAt !== null;
        $state = match (true) {
            $state === 'open' => State::Open,
            $state === 'closed' => $merged ? State::Merged : State::Closed,
            default => throw Read::malformed(),
        };
        $upper = strtoupper($title);
        $marked = $forge === Forge::Forgejo
            && Lists::any(self::FORGEJO_DRAFTS, static fn(
                #[SensitiveParameter]
                string $mark,
            ): bool => str_starts_with($upper, $mark));

        return new self(
            $number,
            $title,
            $body,
            $state,
            $draft || $marked,
            $author,
            $base[0] ?? null,
            $head[0] ?? null,
            $head[1] ?? null,
            $mergedBy,
            $labels,
            $url,
            Read::at($created),
            Read::atAny($updated),
            Read::atAny($mergedAt),
            Read::atAny($closed),
        );
    }

    private static function lab(Node $node): self
    {
        $members = Read::members($node, self::LAB);
        $mergeUser = Account::maybe(Forge::GitLab, Read::maybe($members, 'merge_user'));
        $mergedBy = Account::maybe(Forge::GitLab, Read::maybe($members, 'merged_by'));
        [
            $number,
            $title,
            $body,
            $url,
            $state,
            $author,
            $draft,
            $wip,
            $mergedAt,
            $closed,
            $created,
            $updated,
            $head,
            $base,
            $sha,
            $labels,
        ] = [
            Read::number($members, 'iid'),
            Read::text($members, 'title'),
            Read::maybeText($members, 'description'),
            Read::text($members, 'web_url'),
            Read::text($members, 'state'),
            Account::maybe(Forge::GitLab, Read::maybe($members, 'author')),
            Read::flag($members, 'draft'),
            Read::flag($members, 'work_in_progress'),
            Read::maybeText($members, 'merged_at'),
            Read::maybeText($members, 'closed_at'),
            Read::text($members, 'created_at'),
            Read::maybeText($members, 'updated_at'),
            Read::maybeText($members, 'source_branch'),
            Read::maybeText($members, 'target_branch'),
            Read::maybeText($members, 'sha'),
            Read::texts($members, 'labels'),
        ];
        $state = self::labState($state);

        // `work_in_progress` is the name GitLab gave a draft before `draft`; `merge_user` is the name
        // it gives who merged, `merged_by` the one it gave before and still sends.
        return new self(
            $number,
            $title,
            $body,
            $state,
            $draft || $wip,
            $author,
            $base,
            $head,
            $sha,
            $mergeUser ?? $mergedBy,
            $labels,
            $url,
            Read::at($created),
            Read::atAny($updated),
            Read::atAny($mergedAt),
            Read::atAny($closed),
        );
    }

    /**
     * Where a GitLab merge request whose `state` is `said` stands.
     *
     * @internal
     */
    public static function labState(
        #[SensitiveParameter]
        string $said,
    ): State {
        return match ($said) {
            // Locked is the moment it is merged: it is open until it is.
            'opened', 'locked' => State::Open,
            'merged' => State::Merged,
            'closed' => State::Closed,
            default => throw Read::malformed(),
        };
    }

    /**
     * The branch `node` names, and the commit at its tip, where it names one.
     *
     * @return ?array{string, ?string}
     */
    private static function branch(?Node $node): ?array
    {
        if ($node === null) {
            return null;
        }
        $members = Read::members($node, ['ref', 'sha']);

        return [Read::text($members, 'ref'), Read::maybeText($members, 'sha')];
    }
}
