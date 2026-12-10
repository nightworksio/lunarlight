<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Lunarlight\Forge\Internal\Read;
use Lunarlight\Json\Node;
use SensitiveParameter;

/** A push, as any of the forges describes it. */
final readonly class Push
{
    /** What a reference to a branch starts with. */
    private const string BRANCHES = 'refs/heads/';

    /** What a reference to a tag starts with. */
    private const string TAGS = 'refs/tags/';

    /**
     * @param list<PushedCommit> $commits
     * @param list<string> $paths
     */
    private function __construct(
        #[SensitiveParameter]
        private string $repository,
        #[SensitiveParameter]
        private string $reference,
        #[SensitiveParameter]
        private string $before,
        #[SensitiveParameter]
        private string $after,
        #[SensitiveParameter]
        private array $commits,
        #[SensitiveParameter]
        private array $paths,
        private ?int $total,
        private bool $cutShort,
    ) {}

    /**
     * The push `forge` sent as `node`, its commits read within `limits`.
     *
     * @internal
     */
    public static function read(Forge $forge, Node $node, EventLimits $limits): self
    {
        $gitlab = $forge === Forge::GitLab;
        $members = Read::members($node, $gitlab
            ? ['ref', 'before', 'after', 'commits', 'total_commits_count', 'project']
            : ['ref', 'before', 'after', 'commits', 'total_commits', 'repository']);
        $reference = Read::text($members, 'ref');
        $before = Read::text($members, 'before');
        $after = Read::text($members, 'after');
        $listed = Read::maybe($members, 'commits');
        $listed = $listed === null ? [] : Read::items($listed);
        $total = Read::maybeNumber($members, $gitlab ? 'total_commits_count' : 'total_commits');
        $repository = $gitlab ? Read::project($members) : Read::repository($members);
        $read = array_map(static fn(Node $commit): PushedCommit => PushedCommit::read($forge, $commit), $listed);
        $commits = \array_slice($read, 0, $limits->mostCommits());
        $count = \count($listed);
        $fewer = $total !== null && $total > $count;
        $full = $forge === Forge::GitHub && $count >= $limits->mostGithubPushed();

        return new self(
            $repository,
            $reference,
            $before,
            $after,
            $commits,
            self::changed($commits),
            $total,
            $fewer || $full || $count > $limits->mostCommits(),
        );
    }

    /**
     * Every path `commits` added, modified or removed, each once, in the order they first name it.
     *
     * @param list<PushedCommit> $commits
     *
     * @return list<string>
     */
    private static function changed(
        #[SensitiveParameter]
        array $commits,
    ): array {
        $seen = [];
        $paths = [];
        foreach ($commits as $commit) {
            foreach ([...$commit->added(), ...$commit->modified(), ...$commit->removed()] as $path) {
                // A key is the path behind a mark, as PHP makes a key of digits a number.
                if (!isset($seen["/{$path}"])) {
                    $seen["/{$path}"] = true;
                    $paths[] = $path;
                }
            }
        }

        return $paths;
    }

    /**
     * The full path of the repository it was pushed to: `owner/name`, or a GitLab project's path through
     * its groups.
     */
    public function repository(): string
    {
        return $this->repository;
    }

    /** The reference it moved, in full: `refs/heads/main`, `refs/tags/v1.2.0`. */
    public function reference(): string
    {
        return $this->reference;
    }

    /** The branch it moved, where its reference is a branch's. */
    public function branch(): ?string
    {
        return self::following($this->reference, self::BRANCHES);
    }

    /** The tag it moved, where its reference is a tag's: GitLab's `Tag Push Hook`, and a tag pushed to the others. */
    public function tag(): ?string
    {
        return self::following($this->reference, self::TAGS);
    }

    /** The commit the reference was at before, all zeros where it made the reference. */
    public function before(): string
    {
        return $this->before;
    }

    /** The commit the reference is at after, all zeros where it removed the reference. */
    public function after(): string
    {
        return $this->after;
    }

    /** Whether it made the reference: it was at no commit before, which every forge writes as all zeros. */
    public function created(): bool
    {
        return self::zeros($this->before);
    }

    /** Whether it removed the reference: it is at no commit after. */
    public function deleted(): bool
    {
        return self::zeros($this->after);
    }

    /**
     * The commits it lists, oldest first, as the forge lists them, and no more than
     * {@see EventLimits::mostCommits()}.
     *
     * @return list<PushedCommit>
     */
    public function commits(): array
    {
        return $this->commits;
    }

    /**
     * Every path those commits added, modified or removed, each once, in the order they first name
     * it: each commit's added paths, then its modified ones, then its removed ones. Where
     * {@see Push::cutShort()} holds, the commits left out may have changed others.
     *
     * @return list<string>
     */
    public function paths(): array
    {
        return $this->paths;
    }

    /**
     * How many commits were pushed, where the forge says: GitLab's `total_commits_count`, and
     * Forgejo's and Gitea's `total_commits`. GitHub says nothing.
     */
    public function total(): ?int
    {
        return $this->total;
    }

    /**
     * Whether its commits may be fewer than were pushed, so that what they changed is not all the
     * push changed, and a caller who needs it all compares `before` with `after` through the
     * forge's API. It holds where the forge says more were pushed than it lists, where GitHub,
     * which does not say, lists as many as it lists at most, and where more are listed than are
     * read.
     */
    public function cutShort(): bool
    {
        return $this->cutShort;
    }

    /** The text after `prefix` in `reference`, where it starts with it. */
    private static function following(
        #[SensitiveParameter]
        string $reference,
        string $prefix,
    ): ?string {
        return str_starts_with($reference, $prefix) ? substr($reference, \strlen($prefix)) : null;
    }

    /** Whether `sha` names no commit, as every forge writes that: all zeros. */
    private static function zeros(
        #[SensitiveParameter]
        string $sha,
    ): bool {
        return $sha !== '' && trim($sha, '0') === '';
    }
}
