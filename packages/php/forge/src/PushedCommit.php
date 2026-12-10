<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Lunarlight\Forge\Internal\Read;
use Lunarlight\Json\Node;
use SensitiveParameter;

/** A commit a push lists, with the paths it changed. */
final readonly class PushedCommit
{
    /** What a commit of a push is read by, on every forge. */
    private const array PUSHED = [
        'id', 'message', 'url', 'timestamp', 'author', 'committer', 'added', 'modified', 'removed',
    ];

    /**
     * @param list<string> $added
     * @param list<string> $modified
     * @param list<string> $removed
     */
    private function __construct(
        private Commit $commit,
        #[SensitiveParameter]
        private array $added,
        #[SensitiveParameter]
        private array $modified,
        #[SensitiveParameter]
        private array $removed,
    ) {}

    /**
     * The commit `node` describes, as a push of `forge`'s lists one, its time read as `forge` writes
     * one.
     *
     * @internal
     */
    public static function read(Forge $forge, Node $node): self
    {
        $members = Read::members($node, self::PUSHED);
        $sha = Read::text($members, 'id');
        $message = Read::text($members, 'message');
        $url = Read::maybeText($members, 'url');
        $timestamp = Read::maybeText($members, 'timestamp');
        $author = self::who(Read::maybe($members, 'author'));
        $committer = self::who(Read::maybe($members, 'committer'));
        [$added, $modified, $removed] = [
            self::paths(Read::maybe($members, 'added')),
            self::paths(Read::maybe($members, 'modified')),
            self::paths(Read::maybe($members, 'removed')),
        ];
        $at = $forge === Forge::GitLab ? Read::hookAtAny($timestamp) : Read::atAny($timestamp);

        return new self(
            new Commit(
                $sha,
                $message,
                $author === null ? null : new Person($author[0], $author[1], $at),
                $committer === null ? null : new Person($committer[0], $committer[1], null),
                $author[2] ?? null,
                [],
                $url,
            ),
            $added,
            $modified,
            $removed,
        );
    }

    /**
     * The name, the email and any login of whom `node` names, where it names anyone.
     *
     * @return ?array{string, string, ?string}
     */
    private static function who(?Node $node): ?array
    {
        if ($node === null) {
            return null;
        }
        $members = Read::members($node, ['name', 'email', 'username']);

        return [Read::text($members, 'name'), Read::text($members, 'email'), Read::maybeText($members, 'username')];
    }

    /**
     * The paths `node` lists, where it lists any.
     *
     * @return list<string>
     */
    private static function paths(?Node $node): array
    {
        return $node === null ? [] : array_map(Read::textOf(...), Read::items($node));
    }

    /**
     * The commit: its sha, message, author and web page, the time the forge gives it as its
     * author's, the committer where the forge names one, and the login GitHub, Forgejo and Gitea
     * matched its author to. A push names no parents.
     */
    public function commit(): Commit
    {
        return $this->commit;
    }

    /**
     * The paths it added.
     *
     * @return list<string>
     */
    public function added(): array
    {
        return $this->added;
    }

    /**
     * The paths it modified.
     *
     * @return list<string>
     */
    public function modified(): array
    {
        return $this->modified;
    }

    /**
     * The paths it removed.
     *
     * @return list<string>
     */
    public function removed(): array
    {
        return $this->removed;
    }
}
