<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use Lunarlight\Http\Flow;
use Lunarlight\Http\Method;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Http\Step;

/** A flow that asks for each URL in turn with `GET`, and finds the status each was answered with. */
final class Each implements Flow
{
    /** @var list<int> */
    private array $found = [];

    /** @param list<string> $urls */
    public function __construct(private readonly array $urls)
    {
    }

    public function start(): Request
    {
        $this->found = [];

        return new Request(Method::Get, $this->urls[0] ?? '');
    }

    public function answer(Response $response): Step
    {
        $this->found[] = $response->status;
        $next = $this->urls[\count($this->found)] ?? null;

        return $next === null ? Step::done($this->found) : Step::send(new Request(Method::Get, $next));
    }
}
