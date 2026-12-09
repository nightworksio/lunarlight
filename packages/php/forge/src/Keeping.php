<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Lunarlight\Forge\Internal\Answer;
use Lunarlight\Forge\Internal\Written;
use Lunarlight\Http\Done;
use Lunarlight\Http\Flow;
use Lunarlight\Http\Flows;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Http\Send;
use Lunarlight\Http\Step;
use SensitiveParameter;

/**
 * The flow that keeps a comment on an issue or a pull request up to date: the first, oldest first,
 * that carries its marker is edited to its text, or left as it is where it holds it already, and
 * where none does within the limits its comments are listed within, one is made. It finds null
 * where the forge has no such issue, pull request or repository, or shows none to the token.
 *
 * The marker is written at the end of the text, on a line of its own, as an HTML comment, which the
 * forges show nothing of. Anyone who may comment may write it too, so a caller that can say who
 * writes the comment says so with {@see Keeping::by()}, and a comment of anyone else is not taken
 * for it.
 *
 * @implements Flow<?Kept>
 */
final class Keeping implements Flow
{
    /** The stage at which the comments are listed. */
    private const string LISTING = 'listing';

    /** The stage at which the comment found is edited. */
    private const string EDITING = 'editing';

    /** The stage at which a comment is made. */
    private const string MAKING = 'making';

    /** @var self::LISTING|self::EDITING|self::MAKING */
    private string $stage = self::LISTING;

    /**
     * @param Listing<Comment> $list
     *
     * @internal
     */
    public function __construct(
        private readonly Repository $repository,
        private readonly On $on,
        #[SensitiveParameter]
        private readonly string $marker,
        #[SensitiveParameter]
        private readonly string $body,
        private readonly Listing $list,
        #[SensitiveParameter]
        private readonly ?string $author = null,
    ) {}

    /**
     * The same flow, taking only a comment `login` wrote for the one it keeps: the account whose
     * token the flow is run with.
     */
    public function by(#[SensitiveParameter] string $login): self
    {
        return new self($this->repository, $this->on, $this->marker, $this->body, $this->list, $login);
    }

    public function start(): Request
    {
        $this->stage = self::LISTING;

        return $this->list->start();
    }

    /**
     * @throws ForgeError where the forge refuses a page of comments or the comment written, or
     *                    answers what is too long, not a listing or not a comment
     */
    public function answer(Response $response): Step
    {
        $forge = $this->repository->forge();
        if ($this->stage !== self::LISTING) {
            $written = Comment::one($forge, Answer::checked($forge, $response));

            return new Done(new Kept($this->stage === self::EDITING ? Kept::EDITED : Kept::MADE, $written));
        }
        $listed = $this->list->step($response);
        if ($listed instanceof Request) {
            return new Send($listed);
        }
        if ($listed === null) {
            return new Done(null);
        }
        foreach ($listed->items() as $comment) {
            if (!$this->holds($comment)) {
                continue;
            }
            if ($comment->body() === $this->body) {
                return new Done(new Kept(Kept::UNCHANGED, $comment));
            }
            $this->stage = self::EDITING;

            return new Send($this->write($comment->id()));
        }
        $this->stage = self::MAKING;

        return new Send($this->write(null));
    }

    /**
     * What the flow finds, each request it asks for sent by `send`, the caller's client, which
     * answers it or throws: a {@see ForgeError::unanswered()} where nothing answered.
     *
     * @param callable(Request): Response $send
     *
     * @return ?Kept
     *
     * @throws ForgeError
     */
    public function run(callable $send): mixed
    {
        return Flows::run($this, $send);
    }

    /** Whether `comment` is the one kept. */
    private function holds(Comment $comment): bool
    {
        $author = $this->author === null || $comment->author()?->login() === $this->author;

        return $author && str_contains($comment->body(), $this->marker);
    }

    /**
     * The request that writes the text: to the comment `id` where it edits one, and as a new comment
     * where it does not.
     */
    private function write(?int $id): Request
    {
        $number = $this->on->number;
        $notes = ($this->on->pull ? '/merge_requests/' : '/issues/') . "{$number}/notes";
        [$method, $tail] = match (true) {
            $this->repository->forge() === Forge::GitLab => $id === null ? ['POST', $notes] : ['PUT', "{$notes}/{$id}"],
            $id === null => ['POST', "/issues/{$number}/comments"],
            default => ['PATCH', "/issues/comments/{$id}"],
        };

        return $this->repository->api()->request(
            $method,
            $this->repository->url() . $tail,
            Written::object(['body' => $this->body]),
        );
    }
}
