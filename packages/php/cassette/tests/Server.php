<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Tests;

use Closure;
use Lunarlight\Cassette\Http;
use Lunarlight\Cassette\Sent;
use Lunarlight\Http\Response;
use RuntimeException;
use Throwable;

/** A server a test writes: what it answers is what a closure says of each request. */
final readonly class Server implements Http
{
    /** @param Closure(Sent): Response $answers */
    public function __construct(private Closure $answers) {}

    /** A server that answers each request with the next of `answers`, and throws where one is an error. */
    public static function scripted(Response|Throwable ...$answers): self
    {
        $left = array_values($answers);

        return new self(static function () use (&$left): Response {
            $next = array_shift($left) ?? new RuntimeException('nothing more');
            if ($next instanceof Throwable) {
                throw $next;
            }

            return $next;
        });
    }

    public function send(Sent $request): Response
    {
        return ($this->answers)($request);
    }
}
