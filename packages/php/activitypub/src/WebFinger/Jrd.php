<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\WebFinger;

use Lunarlight\Bytes\Lists;
use Lunarlight\ActivityPub\ActivityPubError;
use Lunarlight\ActivityPub\Internal\Read;
use Lunarlight\ActivityPub\Internal\Write;
use Lunarlight\ActivityPub\Limits;
use Lunarlight\ActivityPub\Media;
use Lunarlight\Http\MediaReading;
use SensitiveParameter;

/** A JSON Resource Descriptor: what WebFinger answers of a resource. */
final readonly class Jrd
{
    /** The relation of the link that names an actor's document. */
    public const string SELF = 'self';

    /**
     * A JRD of `subject`, with no alias and no link unless they are given.
     *
     * @param list<string> $aliases
     * @param list<Link> $links
     */
    public function __construct(
        #[SensitiveParameter]
        public ?string $subject = null,
        #[SensitiveParameter]
        public array $aliases = [],
        #[SensitiveParameter]
        public array $links = [],
    ) {}

    /**
     * What WebFinger answers of `account`, whose actor has the id `actor`: the actor's id as an
     * alias, and as the target of a `self` link of ActivityPub JSON.
     */
    public static function ofActor(Account $account, #[SensitiveParameter] string $actor): self
    {
        return new self($account->uri())
            ->alias($actor)
            ->link(new Link(self::SELF)->typed(Media::ACTIVITY_JSON)->to($actor));
    }

    /** The JRD, with `alias` among its aliases. */
    public function alias(#[SensitiveParameter] string $alias): self
    {
        return new self($this->subject, [...$this->aliases, $alias], $this->links);
    }

    /** The JRD, with `link` among its links. */
    public function link(Link $link): self
    {
        return new self($this->subject, $this->aliases, [...$this->links, $link]);
    }

    /**
     * The JRD `body` is, read within `limits`. A link that names no relation is refused, and so
     * is a member read that is not of its type; members that are not read, such as `properties`,
     * may be anything.
     */
    public static function read(#[SensitiveParameter] string $body, Limits $limits = new Limits()): self
    {
        $root = Read::object($body, $limits);
        $links = Read::member($root, 'links') ?? [];
        if (!\is_array($links)) {
            throw new ActivityPubError('shape');
        }
        $read = [];
        foreach ($links as $link) {
            $read[] = Link::read($link);
        }
        $subject = Read::text($root, 'subject');
        $aliases = Read::strings(Read::member($root, 'aliases') ?? []);

        return new self($subject, $aliases, $read);
    }

    /**
     * The id of the actor it names: the target of its first `self` link whose type is
     * ActivityPub JSON, as servers write either of its two media types, each type read as `reading`
     * says. One with no such link is refused as `no_actor`.
     */
    public function actor(MediaReading $reading = MediaReading::Strict): string
    {
        foreach ($this->links as $link) {
            if ($link->rel === self::SELF && Media::isActivityJson($link->kind, $reading) && $link->href !== null) {
                return $link->href;
            }
        }

        throw new ActivityPubError('no_actor');
    }

    /**
     * Whether it is an answer about `resource`: its subject or one of its aliases names it. An
     * account is compared without regard to case, as servers take an account's name in any case;
     * a URL is compared as it is written.
     */
    public function names(Resource $resource): bool
    {
        $uri = $resource->uri();
        $account = $resource->account !== null;
        $named = $this->subject === null ? $this->aliases : [$this->subject, ...$this->aliases];

        return Lists::any(
            $named,
            static fn(
                #[SensitiveParameter]
                string $one,
            ): bool => $one === $uri || ($account && strcasecmp($one, $uri) === 0),
        );
    }

    /**
     * The JRD as JSON text, to be served as {@see Media::JRD_JSON}: its subject, its aliases where
     * it has any, and its links, in the order RFC 7033 lists them, each link's template last, and
     * what it does not have left out, as the Rust crate writes it.
     */
    public function toJson(): string
    {
        return Write::object([
            ['subject', Write::maybe($this->subject)],
            ['aliases', $this->aliases === [] ? null : Write::array(array_map(Write::string(...), $this->aliases))],
            ['links', Write::array(array_map(static fn(Link $link): string => $link->json(), $this->links))],
        ]);
    }
}
