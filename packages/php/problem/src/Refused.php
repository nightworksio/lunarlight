<?php

declare(strict_types=1);

namespace Lunarlight\Problem;

use RuntimeException;
use SensitiveParameter;

/**
 * Every way an index may not take the place of the published one, and at least one: all of
 * them, so they are put right in one go. Its message has a line for each.
 */
final class Refused extends RuntimeException
{
    /** @internal */
    public function __construct(
        /** @var non-empty-list<Refusal> */
        #[SensitiveParameter]
        public readonly array $refusals,
    ) {
        parent::__construct(implode("\n", $refusals));
    }

    /**
     * The first way it may not, which {@see self::$refusals} begins with: the one a caller that
     * answers a single reason answers.
     */
    public function reason(): Refusal
    {
        return $this->refusals[0];
    }
}
