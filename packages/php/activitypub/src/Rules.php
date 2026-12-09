<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

use Lunarlight\Http\MediaReading;

/**
 * What a document is read within: its limits, the ids it and the documents it names may have, how
 * one without a context is read, and how the media type it is answered as is read. By default the
 * default limits, HTTPS ids with no port, a context required, and a media type read strictly, as
 * RFC 9110 writes one, unless a caller that has to take what some servers write asks for a lenient
 * reading.
 */
final readonly class Rules
{
    /** The largest count read: 2^53 - 1, the largest whole number every JSON reader holds exactly. */
    public const int MOST_COUNT = 9_007_199_254_740_991;

    public function __construct(
        public Limits $limits = new Limits(),
        public Ids $ids = new Ids(),
        public Context $context = Context::Required,
        public MediaReading $media = MediaReading::Strict,
    ) {}
}
