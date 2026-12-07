<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use Closure;
use Lunarlight\Forge\Internal\Answer;
use Lunarlight\Forge\Internal\Driven;
use Lunarlight\Http\Response;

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
    public function answer(Response $response): Step
    {
        if ($response->status === 404) {
            return new Done(null);
        }

        return new Done(($this->read)($this->forge, Answer::checked($this->forge, $response)));
    }

    public function run(callable $send): mixed
    {
        return Driven::run($this, $send);
    }
}
