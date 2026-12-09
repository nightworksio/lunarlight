<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

use Lunarlight\Http\MediaReading;
use Lunarlight\Http\MediaType;
use SensitiveParameter;

/** The media types and the names ActivityPub's documents are served and written with. */
final class Media
{
    /** The media type an activity is sent as and a document is served and asked for as. */
    public const string ACTIVITY_JSON = 'application/activity+json';

    /** The other media type a document is served as: JSON-LD under the Activity Streams profile. */
    public const string LD_JSON = 'application/ld+json; profile="https://www.w3.org/ns/activitystreams"';

    /** The media type a WebFinger answer is served as (RFC 7033). */
    public const string JRD_JSON = 'application/jrd+json';

    /** The Activity Streams context, which a document names as its `@context`, alone or among others. */
    public const string STREAMS = 'https://www.w3.org/ns/activitystreams';

    /** The same context written over plain HTTP, which some servers write and every reader takes. */
    public const string STREAMS_HTTP = 'http://www.w3.org/ns/activitystreams';

    /** Everyone, as an activity addresses them. */
    public const string PUBLIC = 'https://www.w3.org/ns/activitystreams#Public';

    /**
     * Whether a document answered with the `Content-Type` `contentType` is an ActivityPub
     * document: `application/activity+json` with any parameters, or `application/ld+json` with a
     * `profile` that names the Activity Streams context among its URIs. The type is read as the http
     * package reads a media type as `reading` says, in any case, and a field that is none is no
     * document.
     *
     * A server answers a page meant for a browser at the same URL, and a page read as a document
     * would be read as whatever it happens to say.
     */
    public static function isActivityJson(
        #[SensitiveParameter]
        ?string $contentType,
        MediaReading $reading = MediaReading::Strict,
    ): bool {
        $media = $contentType === null ? null : MediaType::read($contentType, $reading);

        return match ($media?->essence()) {
            self::ACTIVITY_JSON => true,
            'application/ld+json' => \in_array(self::STREAMS, explode(' ', $media->parameter('profile') ?? ''), true),
            default => false,
        };
    }
}
