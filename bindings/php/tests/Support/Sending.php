<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use Lunarlight\Http\Flow;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Http\Step;

/** A flow that sends one request, and finds the status it was answered with. */
final class Sending implements Flow
{
    public function __construct(private readonly Request $request)
    {
    }

    public function start(): Request
    {
        return $this->request;
    }

    public function answer(Response $response): Step
    {
        return Step::done($response->status);
    }
}
