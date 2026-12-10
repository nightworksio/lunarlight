<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Closure;
use DateTimeInterface;
use Lunarlight\Forge\Internal\Answer;
use Lunarlight\Http\Base;
use Lunarlight\Http\Done;
use Lunarlight\Http\Flow;
use Lunarlight\Http\Flows;
use Lunarlight\Http\Link;
use Lunarlight\Http\LinkError;
use Lunarlight\Http\Plain;
use Lunarlight\Http\Reference;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Http\Send;
use Lunarlight\Http\Step;
use Lunarlight\Http\Url;
use SensitiveParameter;

/**
 * The flow of a listing: every item, in the order the forge lists them, page by page, or null
 * where the forge has no such repository, or shows none to the token.
 *
 * The next page is the one the page's `Link` names as `next`, read as RFC 8288 writes it, wherever
 * among its links and in whatever case, and only below the API it was asked of, where its token
 * may go. Where a page has no `Link` at all, as some of Forgejo's listings do not, the next is
 * asked for by its number: on GitHub and GitLab after a full page, and on Forgejo after any page
 * that lists anything, since Forgejo lists no more than its operator allows, which may be fewer
 * than were asked for. A page that lists nothing ends the listing.
 *
 * It is not `List`, which PHP keeps for itself.
 *
 * @template T
 *
 * @implements Flow<?Listed<T>>
 */
final class Listing implements Flow
{
    /**
     * Where a listing stands after a page that is found as any listing's next page is.
     *
     * @internal
     */
    public const int PAGED = 0;

    /**
     * Where a listing stands after a page that is all the forge lists, as GitHub answers a tree
     * whole, in one page.
     *
     * @internal
     */
    public const int LAST = 1;

    /**
     * Where a listing stands after a page that is only part of what it lists, past which the
     * forge lists no more, as GitHub cuts a tree short past its own limit.
     *
     * @internal
     */
    public const int CUT = 2;

    /** The schemes a URL parser reads by rules of their own, so that one it cannot read is no URL. */
    private const array SPECIAL = ['http', 'https', 'ws', 'wss', 'ftp'];

    private string $url;

    private int $pages = 0;

    /** @var list<T> */
    private array $found = [];

    /**
     * The listing of `first`, the URL of its first page, each page read by `read`, which answers
     * the items it lists that are asked for, how many it lists in all, and where the listing stands
     * after it, {@see Listing::PAGED} where it does not say; `since` names the query parameter that
     * asks for the items changed since a moment, where the listing has one.
     *
     * @param Closure(Forge, string): array{0: list<T>, 1: int, 2?: self::PAGED|self::LAST|self::CUT} $read
     *
     * @internal
     */
    public function __construct(
        private readonly Repository $repository,
        #[SensitiveParameter]
        private string $first,
        private readonly Closure $read,
        #[SensitiveParameter]
        private readonly ?string $since = null,
    ) {
        $this->url = $first;
    }

    /**
     * The same listing, of the issues changed since `moment` alone: GitHub's and Forgejo's `since`,
     * GitLab's `updated_after`.
     *
     * @return self<T>
     *
     * @throws ForgeError {@see Kind::Unsupported} where it is not a listing of issues
     */
    public function since(Moment|DateTimeInterface $moment): self
    {
        if ($this->since === null) {
            throw new ForgeError(Kind::Unsupported);
        }
        $moment = $moment instanceof Moment ? $moment : Moment::of($moment);

        return $this->asking($this->since, (string) $moment);
    }

    /**
     * The same listing, its first page asking for `name=value` too.
     *
     * @return self<T>
     *
     * @internal
     */
    public function asking(string $name, #[SensitiveParameter] string $value): self
    {
        return new self($this->repository, "{$this->first}&{$name}={$value}", $this->read, $this->since);
    }

    public function start(): Request
    {
        $this->pages = 1;
        $this->url = $this->first;
        $this->found = [];

        return $this->page($this->first);
    }

    /**
     * @throws ForgeError where the forge refuses a page, answers one that is too long or not a
     *                    listing, or names a next page that cannot be read or is outside its API
     */
    public function answer(#[SensitiveParameter] Response $response): Step
    {
        $step = $this->step($response);

        return $step instanceof Request ? new Send($step) : new Done($step);
    }

    /**
     * What follows `response`: the request for the next page, or what was found, null where the
     * forge has no such repository; for a flow that holds a listing within it.
     *
     * @return Request|Listed<T>|null
     *
     * @throws ForgeError as {@see Listing::answer()} throws
     *
     * @internal
     */
    public function step(#[SensitiveParameter] Response $response): Request|Listed|null
    {
        if ($this->pages === 1 && $response->status === 404) {
            return null;
        }
        $forge = $this->repository->forge();
        $page = ($this->read)($forge, Answer::checked($forge, $response));
        [$items, $listed] = $page;
        $end = $page[2] ?? self::PAGED;
        $this->found = [...$this->found, ...$items];
        if ($end === self::CUT) {
            return $this->done(false);
        }
        $limits = $this->repository->api()->readWithin();
        $next = $listed === 0 || $end === self::LAST ? null : $this->next($response, $listed);
        if ($next === null) {
            return $this->done(true);
        }
        if (\count($this->found) >= $limits->mostItems() || $this->pages >= $limits->mostPages()) {
            return $this->done(false);
        }
        ++$this->pages;
        $this->url = $next;

        return $this->page($next);
    }

    /**
     * What the flow finds, each request it asks for sent by `send`, the caller's client, which
     * answers it or throws: a {@see ForgeError::unanswered()} where nothing answered.
     *
     * @param callable(Request): Response $send
     *
     * @return ?Listed<T>
     *
     * @throws ForgeError
     */
    public function run(callable $send): mixed
    {
        return Flows::run($this, $send);
    }

    /** A request for the page at `url`. */
    private function page(#[SensitiveParameter] string $url): Request
    {
        return $this->repository->api()->request('GET', $url);
    }

    /** The page after the one `response` answered, which listed `listed` items in all. */
    private function next(#[SensitiveParameter] Response $response, int $listed): ?string
    {
        try {
            $links = $response->links();
        } catch (LinkError) {
            throw new ForgeError(Kind::BadLink);
        }
        $target = array_find($links, static fn(Link $link): bool => $link->is('next'));
        if ($target !== null) {
            $next = $this->joined($target->target()->expose());
            if (!$this->below($next)) {
                throw new ForgeError(Kind::Elsewhere, origin: Base::originOf($next));
            }

            return $next;
        }
        $forge = $this->repository->forge();
        $full = $forge === Forge::Forgejo || $listed >= $this->repository->api()->readWithin()->pageOn($forge);

        return $links === [] && $full ? "{$this->first}&page=" . ($this->pages + 1) : null;
    }

    /**
     * `target` read against the page it was found on, and written as a URL parser writes it.
     *
     * @throws ForgeError {@see Kind::BadLink} where it is no URL
     */
    private function joined(#[SensitiveParameter] string $target): string
    {
        // The page's URL has a scheme, so it is a base every reference resolves against.
        $resolved = Reference::resolve($this->url, $target);
        \assert($resolved !== null);
        $parsed = Url::parse($resolved);
        if ($parsed !== null) {
            return $parsed->href();
        }
        // A URL of a scheme a parser reads by no rules of its own is one it takes as written.
        $scheme = strtolower(Reference::split($resolved)->scheme() ?? '');

        return \in_array($scheme, self::SPECIAL, true) ? throw new ForgeError(Kind::BadLink) : $resolved;
    }

    /**
     * Whether `url` is below the API. Its base was read as the caller allowed when it was given, and
     * is read here again only to tell what is below it, which it is always read as.
     */
    private function below(#[SensitiveParameter] string $url): bool
    {
        return Base::new($this->repository->api()->base(), Plain::Allowed)->holds($url);
    }

    /**
     * What was found, whole where it is every item the forge lists.
     *
     * @return Listed<T>
     */
    private function done(bool $whole): Listed
    {
        $most = $this->repository->api()->readWithin()->mostItems();
        $found = $this->found;
        $this->found = [];

        return new Listed(\array_slice($found, 0, $most), $whole && \count($found) <= $most);
    }
}
