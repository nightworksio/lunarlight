<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

/**
 * What a document is read within: its limits, the ids it and the documents it names may have, and
 * how one without a context is read. By default the default limits, HTTPS ids with no port, and a
 * context required.
 */
final readonly class Rules
{
    /** The largest count read: 2^53 - 1, the largest whole number every JSON reader holds exactly. */
    public const int MOST_COUNT = 9_007_199_254_740_991;

    public function __construct(
        public Limits $limits = new Limits(),
        public Ids $ids = new Ids(),
        public Context $context = Context::Required,
    ) {}
}
