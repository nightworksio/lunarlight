<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

/**
 * Send this request, and hand its answer to the flow.
 *
 * @implements Step<never>
 */
final readonly class Send implements Step
{
    /** @internal */
    public function __construct(public Request $request) {}
}
