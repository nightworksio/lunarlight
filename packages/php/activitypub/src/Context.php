<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

/** How a document that names no `@context` is read. */
enum Context
{
    /**
     * It is refused: a document that names no context may be any JSON a server answers, and only
     * one that names Activity Streams says it is written in its terms.
     */
    case Required;

    /**
     * It is read as if it named Activity Streams, as Activity Streams 2.0 asks of a document served
     * as `application/activity+json`.
     */
    case Assumed;
}
