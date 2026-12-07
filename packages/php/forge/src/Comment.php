<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Lunarlight\Forge\Internal\Read;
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
        $gitlab = $forge === Forge::GitLab;
        $members = Read::members(Read::root($body), $gitlab
            ? ['id', 'body', 'author', 'created_at']
            : ['id', 'body', 'user', 'html_url', 'created_at']);
        [$id, $text, $author, $url, $created] = [
            Read::number($members, 'id'),
            Read::maybeText($members, 'body'),
            Account::maybe($forge, Read::maybe($members, $gitlab ? 'author' : 'user')),
            $gitlab ? null : Read::maybeText($members, 'html_url'),
            Read::text($members, 'created_at'),
        ];

        return new self($id, $text ?? '', $author, $url, Read::at($created));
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
