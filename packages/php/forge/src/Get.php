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
 * The flow that reads one item: it, or null where the forge has none, or shows none to the token.
 *
 * @template T of object
 *
 * @implements Flow<?T>
 */
final readonly class Get implements Flow
{
    /**
     * @param Closure(Forge, string): ?T $read what reads the item, null where the answer is not one
     *                                         of the items asked for, as GitHub answers a pull
     *                                         request asked for as an issue
     *
     * @internal
     */
    public function __construct(private Forge $forge, private Request $request, private Closure $read) {}

    public function start(): Request
    {
        return $this->request;
    }

    /** @throws ForgeError where the forge refuses, or answers what is too long or not the item */
    public function answer(#[SensitiveParameter] Response $response): Step
    {
        if ($response->status === 404) {
            return new Done(null);
        }

        return new Done(($this->read)($this->forge, Answer::checked($this->forge, $response)));
    }

    /**
     * What the flow finds, each request it asks for sent by `send`, the caller's client, which
     * answers it or throws: a {@see ForgeError::unanswered()} where nothing answered.
     *
     * @param callable(Request): Response $send
     *
     * @return ?T
     *
     * @throws ForgeError
     */
    public function run(callable $send): mixed
    {
        return Flows::run($this, $send);
    }
}
