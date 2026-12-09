<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Lunarlight\Forge\Internal\Read;
use Lunarlight\Json\Node;
use SensitiveParameter;

/** A comment on an issue or a pull request, GitLab's note, as any of the forges describes it. */
final readonly class Comment
{
    private function __construct(
        private int $id,
        #[SensitiveParameter]
        private string $body,
        private ?Account $author,
        #[SensitiveParameter]
        private ?string $url,
        private Moment $created,
    ) {}

    /**
     * The comment `forge` answered with: GitHub's and Forgejo's comment, GitLab's note.
     *
     * @internal
     */
    public static function one(Forge $forge, #[SensitiveParameter] string $body): self
    {
        return self::read($forge, Read::root($body))[0];
    }

    /**
     * The comments one page of `forge`'s comments on an issue or a pull request lists, oldest first,
     * GitLab's notes the system wrote of what was done left out; how many it lists in all; and where
     * the listing stands after it. Forgejo answers every comment in one page, as it pages none of
     * them, and so it is the last.
     *
     * @return array{list<self>, int, Listing::PAGED|Listing::LAST}
     *
     * @internal
     */
    public static function page(Forge $forge, #[SensitiveParameter] string $body): array
    {
        $nodes = Read::items(Read::root($body));
        $comments = [];
        foreach ($nodes as $node) {
            [$comment, $system] = self::read($forge, $node);
            if (!$system) {
                $comments[] = $comment;
            }
        }

        return [$comments, \count($nodes), $forge === Forge::Forgejo ? Listing::LAST : Listing::PAGED];
    }

    /**
     * The comment `node` describes, as `forge` writes one, and whether it is a note GitLab's system
     * wrote.
     *
     * @return array{self, bool}
     */
    private static function read(Forge $forge, Node $node): array
    {
        $gitlab = $forge === Forge::GitLab;
        $members = Read::members($node, $gitlab
            ? ['id', 'body', 'author', 'created_at', 'system']
            : ['id', 'body', 'user', 'html_url', 'created_at']);
        [$id, $text, $author, $url, $created] = [
            Read::number($members, 'id'),
            Read::maybeText($members, 'body'),
            Account::maybe($forge, Read::maybe($members, $gitlab ? 'author' : 'user')),
            $gitlab ? null : Read::maybeText($members, 'html_url'),
            Read::text($members, 'created_at'),
        ];

        $system = $gitlab && Read::flag($members, 'system');

        return [new self($id, $text ?? '', $author, $url, Read::at($created)), $system];
    }

    /** Its id, the forge's own. */
    public function id(): int
    {
        return $this->id;
    }

    /** Its text. */
    public function body(): string
    {
        return $this->body;
    }

    /** Who wrote it, where the forge names them. */
    public function author(): ?Account
    {
        return $this->author;
    }

    /** Its web page, on GitHub and Forgejo; GitLab names none for a note. */
    public function url(): ?string
    {
        return $this->url;
    }

    /** When it was written. */
    public function created(): Moment
    {
        return $this->created;
    }
}
