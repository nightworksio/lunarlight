<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Lunarlight\Http\Response;

/**
 * A conversation with a forge, held as values: it asks for each request to be sent, and reads each
 * answer, and sends nothing itself. So the same code runs on any client, a recorded one included:
 * a caller calls {@see Flow::start()} and then {@see Flow::answer()} with each response until it
 * is done, or hands its client to `run`.
 *
 * @template-covariant T
 */
interface Flow
{
    /** The first request to send. Calling it again starts the conversation over. */
    public function start(): Request;

    /**
     * What follows `response`, the answer to the last request the flow asked for.
     *
     * @return Step<T>
     *
     * @throws ForgeError where the forge refuses, or answers what the flow cannot read
     */
    public function answer(Response $response): Step;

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
    public function run(callable $send): mixed;
}
