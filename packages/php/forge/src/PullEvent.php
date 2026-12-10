<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Lunarlight\Forge\Internal\Read;
use Lunarlight\Json\Node;
use SensitiveParameter;

/** A pull request event, as any of the forges describes it. */
final readonly class PullEvent
{
    /** What GitLab's hook writes of a merge request that is read. */
    private const array MERGE_REQUEST = [
        'iid', 'title', 'description', 'url', 'state', 'action', 'draft', 'work_in_progress', 'source_branch',
        'target_branch', 'last_commit', 'oldrev', 'created_at', 'updated_at',
    ];

    private function __construct(
        #[SensitiveParameter]
        private string $repository,
        private PullAction $action,
        #[SensitiveParameter]
        private string $said,
        #[SensitiveParameter]
        private ?string $before,
        private PullRequest $pull,
    ) {}

    /**
     * The pull request event `forge` sent as `node`.
     *
     * @internal
     */
    public static function read(Forge $forge, Node $node): self
    {
        if ($forge === Forge::GitLab) {
            return self::lab($node);
        }
        $members = Read::members($node, ['action', 'pull_request', 'before', 'repository']);
        $said = Read::text($members, 'action');
        $pull = PullRequest::read($forge, Read::needed($members, 'pull_request'));
        $before = Read::maybeText($members, 'before');

        return new self(Read::repository($members), PullAction::hub($forge, $said, $pull), $said, $before, $pull);
    }

    /** The merge request event GitLab sent as `node`. */
    private static function lab(Node $node): self
    {
        $members = Read::members($node, ['user', 'project', 'object_attributes', 'labels']);
        $user = Read::maybe($members, 'user');
        $repository = Read::project($members);
        $attributes = Read::members(Read::needed($members, 'object_attributes'), self::MERGE_REQUEST);
        $last = Read::maybe($attributes, 'last_commit');
        [$number, $title, $body, $url, $state, $said, $draft, $wip, $head, $base, $sha, $oldrev, $created, $updated] = [
            Read::number($attributes, 'iid'),
            Read::text($attributes, 'title'),
            Read::maybeText($attributes, 'description'),
            Read::text($attributes, 'url'),
            Read::text($attributes, 'state'),
            Read::maybeText($attributes, 'action') ?? '',
            Read::flag($attributes, 'draft'),
            Read::flag($attributes, 'work_in_progress'),
            Read::maybeText($attributes, 'source_branch'),
            Read::maybeText($attributes, 'target_branch'),
            $last === null ? null : Read::text(Read::members($last, ['id']), 'id'),
            Read::maybeText($attributes, 'oldrev'),
            Read::text($attributes, 'created_at'),
            Read::maybeText($attributes, 'updated_at'),
        ];
        $labelled = Read::maybe($members, 'labels');
        $labels = array_map(
            static fn(Node $label): string => Read::text(Read::members($label, ['title']), 'title'),
            $labelled === null ? [] : Read::items($labelled),
        );
        $acted = Account::maybe(Forge::GitLab, $user);
        $action = PullAction::lab($said, $oldrev !== null);
        $pull = new PullRequest(
            $number,
            $title,
            $body,
            PullRequest::labState($state),
            // `work_in_progress` is the name GitLab gave it before `draft`.
            $draft || $wip,
            $action === PullAction::Opened ? $acted : null,
            $base,
            $head,
            $sha,
            $action === PullAction::Merged ? $acted : null,
            $labels,
            $url,
            Read::hookAt($created),
            Read::hookAtAny($updated),
            null,
            null,
        );

        return new self($repository, $action, $said, $oldrev, $pull);
    }

    /** The full path of the repository it is to be merged into. */
    public function repository(): string
    {
        return $this->repository;
    }

    /** What it did to the pull request. */
    public function action(): PullAction
    {
        return $this->action;
    }

    /** The forge's own word for what it did, which {@see PullEvent::action()} reads; empty where GitLab names none. */
    public function said(): string
    {
        return $this->said;
    }

    /**
     * The commit the branch it brings was at before commits were pushed to it, where the forge
     * says: GitHub's `before` and GitLab's `oldrev`. Where it is at after is the pull request's
     * {@see PullRequest::headSha()}.
     */
    public function before(): ?string
    {
        return $this->before;
    }

    /**
     * The pull request, as it is after the event. GitLab's hook names the account that acted alone,
     * so its author is named only where the event opened it, and who merged it only where the event
     * merged it.
     */
    public function pull(): PullRequest
    {
        return $this->pull;
    }
}
