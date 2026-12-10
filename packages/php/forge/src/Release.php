<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Lunarlight\Forge\Internal\Read;
use Lunarlight\Json\Node;
use SensitiveParameter;

/** A release, as any of the forges describes it. */
final readonly class Release
{
    /** What GitHub and Forgejo write of a release that is read. */
    private const array HUB = [
        'tag_name', 'name', 'body', 'draft', 'prerelease', 'html_url', 'created_at', 'published_at',
    ];

    /** What GitLab writes of a release that is read. */
    private const array LAB = [
        'tag_name', 'name', 'description', 'created_at', 'released_at', 'upcoming_release', '_links',
    ];

    /** @internal */
    public function __construct(
        #[SensitiveParameter]
        private string $tag,
        private ?string $name,
        #[SensitiveParameter]
        private ?string $body,
        private bool $draft,
        private ?bool $prerelease,
        private ?bool $upcoming,
        #[SensitiveParameter]
        private string $url,
        private ?Moment $created,
        private ?Moment $published,
    ) {}

    /**
     * The release `node` describes, as `forge` writes one.
     */
    /** @internal */
    public static function read(Forge $forge, Node $node): self
    {
        if ($forge === Forge::GitLab) {
            $members = Read::members($node, self::LAB);
            [$tag, $name, $body, $created, $released, $upcoming, $url] = [
                Read::text($members, 'tag_name'),
                Read::maybeText($members, 'name'),
                Read::maybeText($members, 'description'),
                Read::maybeText($members, 'created_at'),
                Read::maybeText($members, 'released_at'),
                Read::maybeFlag($members, 'upcoming_release'),
                Read::text(Read::members(Read::needed($members, '_links'), ['self']), 'self'),
            ];

            return new self(
                $tag,
                $name,
                $body,
                false,
                null,
                $upcoming,
                $url,
                Read::atAny($created),
                Read::atAny($released),
            );
        }
        $members = Read::members($node, self::HUB);
        [$tag, $name, $body, $draft, $prerelease, $url, $created, $published] = [
            Read::text($members, 'tag_name'),
            Read::maybeText($members, 'name'),
            Read::maybeText($members, 'body'),
            Read::flag($members, 'draft'),
            Read::flag($members, 'prerelease'),
            Read::text($members, 'html_url'),
            Read::maybeText($members, 'created_at'),
            Read::maybeText($members, 'published_at'),
        ];

        return new self(
            $tag,
            $name,
            $body,
            $draft,
            $prerelease,
            null,
            $url,
            Read::atAny($created),
            Read::atAny($published),
        );
    }

    /**
     * The releases one page of `forge`'s lists, and how many it lists.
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
     * The release `forge` answered with.
     *
     * @internal
     */
    public static function one(Forge $forge, #[SensitiveParameter] string $body): self
    {
        return self::read($forge, Read::root($body));
    }

    /** The tag it is of. */
    public function tag(): string
    {
        return $this->tag;
    }

    /** Its name, where it has one. */
    public function name(): ?string
    {
        return $this->name;
    }

    /** Its notes, where it has any. */
    public function body(): ?string
    {
        return $this->body;
    }

    /** Whether it is a draft, which only those who may push see. Never on GitLab, which has none. */
    public function draft(): bool
    {
        return $this->draft;
    }

    /**
     * Whether it is marked a pre-release, on GitHub and Forgejo; null on GitLab, which marks none,
     * and leaves it to the tag to say.
     */
    public function prerelease(): ?bool
    {
        return $this->prerelease;
    }

    /**
     * Whether it is to come, on GitLab: a release whose `released_at` is still ahead, as GitLab
     * marks one, which is published and not a draft. Null on GitHub and Forgejo, which mark none,
     * and where GitLab does not say.
     */
    public function upcoming(): ?bool
    {
        return $this->upcoming;
    }

    /** Its web page. */
    public function url(): string
    {
        return $this->url;
    }

    /** When it was made, where the forge says. */
    public function created(): ?Moment
    {
        return $this->created;
    }

    /**
     * When it was published: GitHub's and Forgejo's `published_at`, none for a draft; GitLab's
     * `released_at`, which may be to come.
     */
    public function published(): ?Moment
    {
        return $this->published;
    }
}
