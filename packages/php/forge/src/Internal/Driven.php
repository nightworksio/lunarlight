<?php

declare(strict_types=1);

namespace Lunarlight\Forge\Internal;

use Lunarlight\Forge\Done;
use Lunarlight\Forge\Flow;
use Lunarlight\Forge\Request;
use Lunarlight\Forge\Send;
use Lunarlight\Http\Response;

/**
 * A flow run through the caller's client.
 *
 * @internal
 */
final class Driven
{
    /**
     * What `flow` finds, each request it asks for sent by `send`.
     *
     * @template T
     *
     * @param Flow<T> $flow
     * @param callable(Request): Response $send
     *
     * @return T
     */
    public static function run(Flow $flow, callable $send): mixed
    {
        $request = $flow->start();
        while (true) {
            $step = $flow->answer($send($request));
            if ($step instanceof Done) {
                return $step->found;
            }
            \assert($step instanceof Send);
            $request = $step->request;
        }
    }
}
