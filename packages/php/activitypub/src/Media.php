<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

use Lunarlight\Bytes\Text;
use Lunarlight\Bytes\Utf8;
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
     * `profile` that names the Activity Streams context among its URIs. The type is read in any
     * case.
     *
     * A server answers a page meant for a browser at the same URL, and a page read as a document
     * would be read as whatever it happens to say.
     */
    public static function isActivityJson(#[SensitiveParameter] ?string $contentType): bool
    {
        if ($contentType === null || !Utf8::is($contentType)) {
            return false;
        }
        [$kind, $parameters] = Text::cut($contentType, ';') ?? [$contentType, ''];

        return match (strtolower(Text::trimmed($kind))) {
            self::ACTIVITY_JSON => true,
            'application/ld+json' => array_any(
                explode(';', $parameters),
                static function (string $parameter): bool {
                    $profile = Text::trimmed($parameter);

                    return str_starts_with($profile, 'profile=')
                        && \in_array(self::STREAMS, explode(' ', trim(substr($profile, 8), '"')), true);
                },
            ),
            default => false,
        };
    }
}
