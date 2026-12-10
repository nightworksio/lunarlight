<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use SensitiveParameter;
use Throwable;

/**
 * A conversation with a service, held as values: it asks for each request to be sent, and reads
 * each answer, and sends nothing itself.
 *
 * A package that talks to a service in more than one request, following a page to the next or a
 * challenge to a token, writes the conversation as a flow. So the same code runs on any client, a
 * recorded one included: {@see Flows::run()} sends each request through the caller's client, and
 * a caller that sends in its own way calls {@see Flow::start()} and then {@see Flow::answer()}
 * with each response until it is done.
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
     * @throws Throwable as the flow says: where the service refuses, or answers what the flow
     *                   cannot read
     */
    public function answer(#[SensitiveParameter] Response $response): Step;
}
