<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Lunarlight\Forge\Internal\Read;
use Lunarlight\Json\Node;
use SensitiveParameter;

/** A commit, as any of the forges describes it. */
final readonly class Commit
{
    /** What GitHub and Forgejo write of a commit that is read. */
    private const array HUB = ['sha', 'html_url', 'commit', 'author', 'parents'];

    /** What GitLab writes of a commit that is read. */
    private const array LAB = [
        'id', 'message', 'author_name', 'author_email', 'authored_date', 'committer_name', 'committer_email',
        'committed_date', 'parent_ids', 'web_url',
    ];

    /**
     * @param list<string> $parents
     *
     * @internal
     */
    public function __construct(
        #[SensitiveParameter]
        private string $sha,
        private string $message,
        private ?Person $author,
        private ?Person $committer,
        #[SensitiveParameter]
        private ?string $login,
        #[SensitiveParameter]
        private array $parents,
        #[SensitiveParameter]
        private ?string $url,
    ) {}

    /**
     * The commit `node` describes, as `forge` writes one.
     */
    private static function read(Forge $forge, Node $node): self
    {
        if ($forge === Forge::GitLab) {
            $members = Read::members($node, self::LAB);
            [
                $sha,
                $message,
                $authorName,
                $authorEmail,
                $authored,
                $committerName,
                $committerEmail,
                $committed,
                $parents,
                $url,
            ] = [
                Read::text($members, 'id'),
                Read::text($members, 'message'),
                Read::maybeText($members, 'author_name'),
                Read::maybeText($members, 'author_email'),
                Read::maybeText($members, 'authored_date'),
                Read::maybeText($members, 'committer_name'),
                Read::maybeText($members, 'committer_email'),
                Read::maybeText($members, 'committed_date'),
                Read::texts($members, 'parent_ids'),
                Read::maybeText($members, 'web_url'),
            ];

            return new self(
                $sha,
                $message,
                self::person($authorName, $authorEmail, $authored),
                self::person($committerName, $committerEmail, $committed),
                null,
                $parents,
                $url,
            );
        }
        $members = Read::members($node, self::HUB);
        $sha = Read::text($members, 'sha');
        $url = Read::maybeText($members, 'html_url');
        $git = Read::members(Read::needed($members, 'commit'), ['message', 'author', 'committer']);
        $message = Read::text($git, 'message');
        $author = self::hubPerson(Read::maybe($git, 'author'));
        $committer = self::hubPerson(Read::maybe($git, 'committer'));
        $login = Read::maybe($members, 'author');
        $login = $login === null ? null : Read::text(Read::members($login, ['login', 'type']), 'login');
        $parents = array_map(
            static fn(Node $parent): string => Read::text(Read::members($parent, ['sha']), 'sha'),
            Read::listed($members, 'parents'),
        );

        return new self($sha, $message, $author, $committer, $login, $parents, $url);
    }

    /**
     * The commits one page of `forge`'s lists, and how many it lists.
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
     * The commit `forge` answered with.
     *
     * @internal
     */
    public static function one(Forge $forge, #[SensitiveParameter] string $body): self
    {
        return self::read($forge, Read::root($body));
    }

    /** Its object id. */
    public function sha(): string
    {
        return $this->sha;
    }

    /** Its message, whole. */
    public function message(): string
    {
        return $this->message;
    }

    /** Who wrote it. */
    public function author(): ?Person
    {
        return $this->author;
    }

    /** Who committed it. */
    public function committer(): ?Person
    {
        return $this->committer;
    }

    /**
     * The login of the account GitHub or Forgejo matched its author's email to, where they matched
     * one. GitLab matches none in its answer.
     */
    public function login(): ?string
    {
        return $this->login;
    }

    /** @return list<string> the object ids of its parents, in order */
    public function parents(): array
    {
        return $this->parents;
    }

    /** Its web page, where the forge names one. */
    public function url(): ?string
    {
        return $this->url;
    }

    /** Someone git recorded, as GitHub and Forgejo write them. */
    private static function hubPerson(?Node $node): ?Person
    {
        if ($node === null) {
            return null;
        }
        $members = Read::members($node, ['name', 'email', 'date']);

        return new Person(
            Read::text($members, 'name'),
            Read::text($members, 'email'),
            Read::atAny(Read::maybeText($members, 'date')),
        );
    }

    /** Someone git recorded, from GitLab's three fields, where it names them. */
    private static function person(
        #[SensitiveParameter]
        ?string $name,
        #[SensitiveParameter]
        ?string $email,
        #[SensitiveParameter]
        ?string $date,
    ): ?Person {
        $at = Read::atAny($date);

        return $name === null && $email === null ? null : new Person($name ?? '', $email ?? '', $at);
    }
}
