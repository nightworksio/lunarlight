<?php

declare(strict_types=1);

namespace Lunarlight\WebPush;

use Lunarlight\Crypto\Coding;

/** Why a push request was not written, by its name in every language. */
enum Kind: string
{
    /** The endpoint is not a push service's URL. */
    case Endpoint = 'endpoint';

    /** The subscription's JSON is not the shape a browser writes. */
    case Subscription = 'subscription';

    /** The browser's `p256dh` or `auth` cannot be read. */
    case Keys = 'keys';

    /** The topic is not one RFC 8030 allows. */
    case Topic = 'topic';

    /** The TTL is longer than a push service reads, or less than none. */
    case Ttl = 'ttl';

    /** The payload and its padding are longer than a push message holds. */
    case TooLong = 'too_long';

    /** The VAPID token would last less than a second or longer than a day. */
    case Lifetime = 'lifetime';

    /** The payload could not be sealed for the browser. */
    case Sealing = 'sealing';

    /** The VAPID token could not be signed. */
    case Signing = 'signing';

    /** What it means, as the Rust crate's `Kind` says it. */
    public function says(): string
    {
        return match ($this) {
            self::Endpoint => 'the endpoint is not an https URL with a host, no login and no fragment, of at most '
                . Endpoint::MOST_BYTES . ' bytes',
            self::Subscription => 'the subscription is not a JSON object of at most ' . Subscription::MOST_BYTES
                . ' bytes with an endpoint and the keys p256dh and auth as text',
            self::Keys => "the browser's p256dh or auth cannot be read",
            self::Topic => 'a topic is 1 to ' . Topic::MOST_CHARS . ' letters, digits, - and _',
            self::Ttl => 'a push service keeps a message for at most ' . Message::MOST_TTL . ' seconds',
            self::TooLong => 'the payload and its padding are longer than the ' . Coding::MOST_PUSH_BYTES
                . ' bytes a push message holds',
            self::Lifetime => 'a VAPID token is good for at least a second and at most 24 hours',
            self::Sealing => 'the payload could not be sealed for the browser',
            self::Signing => 'the VAPID token could not be signed with the key',
        };
    }
}
