<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Lunarlight\Forge\Internal\Read;
use Lunarlight\Json\Node;
use SensitiveParameter;

/** A release event, as any of the forges describes it. */
final readonly class ReleaseEvent
{
    /** What GitLab's `Release Hook` writes that is read: the release is the hook itself. */
    private const array LAB = [
        'action', 'tag', 'name', 'description', 'url', 'created_at', 'released_at', 'project',
    ];

    private function __construct(
        #[SensitiveParameter]
        private string $repository,
        private ReleaseAction $action,
        #[SensitiveParameter]
        private string $said,
        private Release $release,
    ) {}

    /**
     * The release event `forge` sent as `node`.
     *
     * @internal
     */
    public static function read(Forge $forge, Node $node): self
    {
        if ($forge === Forge::GitLab) {
            $members = Read::members($node, self::LAB);
            $said = Read::text($members, 'action');
            [$tag, $name, $body, $url, $created, $released] = [
                Read::text($members, 'tag'),
                Read::maybeText($members, 'name'),
                Read::maybeText($members, 'description'),
                Read::text($members, 'url'),
                Read::maybeText($members, 'created_at'),
                Read::maybeText($members, 'released_at'),
            ];
            $repository = Read::project($members);
            $release = new Release(
                $tag,
                $name,
                $body,
                false,
                null,
                null,
                $url,
                Read::hookAtAny($created),
                Read::hookAtAny($released),
            );

            return new self($repository, ReleaseAction::named($forge, $said), $said, $release);
        }
        $members = Read::members($node, ['action', 'release', 'repository']);
        $said = Read::text($members, 'action');
        $release = Release::read($forge, Read::needed($members, 'release'));

        return new self(Read::repository($members), ReleaseAction::named($forge, $said), $said, $release);
    }

    /** The full path of the repository the release is of. */
    public function repository(): string
    {
        return $this->repository;
    }

    /** What it did to the release. */
    public function action(): ReleaseAction
    {
        return $this->action;
    }

    /** The forge's own word for what it did, which {@see ReleaseEvent::action()} reads. */
    public function said(): string
    {
        return $this->said;
    }

    /**
     * The release, as it is after the event. A GitLab release says nothing of whether it is
     * upcoming, which its hook does not name.
     */
    public function release(): Release
    {
        return $this->release;
    }
}
