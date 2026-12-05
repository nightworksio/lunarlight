<?php

declare(strict_types=1);

namespace Lunarlight\Cassette;

/**
 * What sends a request and hands back what answered it.
 *
 * The recorder sends through one, and a replay is one. A client of the code under test is put in
 * front of it with a few lines, whatever the client is.
 */
interface Http
{
    /**
     * The response to `request`.
     *
     * @throws Unanswered where nothing answered, saying how far the request got
     */
    public function send(Sent $request): Received;
}
