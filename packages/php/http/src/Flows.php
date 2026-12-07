<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use Throwable;

/** A flow run through the caller's client, as the Rust crate's `run` runs one. */
final class Flows
{
    /**
     * What `flow` finds, each request it asks for sent by `send`, the caller's client, which
     * answers it or throws where nothing answered.
     *
     * @template T
     *
     * @param Flow<T> $flow
     * @param callable(Request): Response $send
     *
     * @return T
     *
     * @throws Throwable as the flow fails, or as `send` does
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
