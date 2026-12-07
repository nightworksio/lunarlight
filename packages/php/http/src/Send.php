<?php

declare(strict_types=1);

namespace Lunarlight\Http;

/**
 * Send this request, and hand its answer to the flow.
 *
 * @implements Step<never>
 */
final readonly class Send implements Step
{
    public function __construct(public Request $request) {}
}
