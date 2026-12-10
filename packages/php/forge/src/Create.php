<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Closure;
use Lunarlight\Forge\Internal\Answer;
use Lunarlight\Http\Done;
use Lunarlight\Http\Flow;
use Lunarlight\Http\Flows;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Http\Step;
use SensitiveParameter;

/**
 * The flow that opens an item, a comment or a release, and reads what the forge made of it.
 *
 * Its request is not one that {@see Request::repeats()}: sent twice, it opens two.
 *
 * @template T of object
 *
 * @implements Flow<T>
 */
final readonly class Create implements Flow
{
    /**
     * @param Closure(Forge, string): ?T $read what reads what the forge made
     * @param bool $compared whether it is a write the forge compares with what the branch holds,
     *                       whose conflicts it tells by its own statuses, as
     *                       {@see Answer::written()} reads them
     *
     * @internal
     */
    public function __construct(
        private Forge $forge,
        private Request $request,
        private Closure $read,
        private bool $compared = false,
    ) {}

    public function start(): Request
    {
        return $this->request;
    }

    /**
     * @throws ForgeError where the forge refuses, as it does a repository the token may not write
     *                    to with `404` or `403` and a pull request whose branch has one open with
     *                    `422`, or answers what is too long or not what it made. A write compared
     *                    with what the branch holds is refused as a {@see Kind::Conflict} or a
     *                    {@see Kind::Missing} by the forge's statuses.
     */
    public function answer(#[SensitiveParameter] Response $response): Step
    {
        $body = $this->compared
            ? Answer::written($this->forge, $response)
            : Answer::checked($this->forge, $response);
        $made = ($this->read)($this->forge, $body);

        return new Done($made ?? throw new ForgeError(Kind::Malformed));
    }

    /**
     * What the flow finds, each request it asks for sent by `send`, the caller's client, which
     * answers it or throws: a {@see ForgeError::unanswered()} where nothing answered.
     *
     * @param callable(Request): Response $send
     *
     * @return T
     *
     * @throws ForgeError
     */
    public function run(callable $send): mixed
    {
        return Flows::run($this, $send);
    }
}
