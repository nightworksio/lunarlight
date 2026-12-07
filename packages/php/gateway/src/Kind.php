<?php

declare(strict_types=1);

namespace Lunarlight\Gateway;

/** Why a frame was not read, a frame not sent, or a session stopped, by its name in every language. */
enum Kind: string
{
    case Unreadable = 'unreadable';
    case TooLarge = 'too_large';
    case TooDeep = 'too_deep';
    case Repeated = 'repeated';
    case Malformed = 'malformed';
    case Closed = 'closed';
    case Disabled = 'disabled';
    case Refused = 'refused';
    case Unreachable = 'unreachable';
    case Outside = 'outside';
    case BadUrl = 'bad_url';
    case NotReady = 'not_ready';
    case BadPayload = 'bad_payload';
    case Oversized = 'oversized';
    case Reserved = 'reserved';
    case Limited = 'limited';

    /** What it means, as a sentence without its full stop. */
    public function says(): string
    {
        return match ($this) {
            self::Unreadable => 'the frame is not JSON',
            self::TooLarge => 'the frame is longer than the session reads',
            self::TooDeep => 'the frame nests deeper than the session reads',
            self::Repeated => 'the frame names a member twice',
            self::Malformed => 'the frame is not written as the platform writes one',
            self::Closed => 'the platform closed the connection, and reconnecting cannot help',
            self::Disabled => 'Socket Mode is turned off for the app',
            self::Refused => 'the platform refused the token or the request for a connection',
            self::Unreachable => 'the request for a connection may not reach its host',
            self::Outside => 'the platform named an address outside the domains the session may connect to',
            self::BadUrl => 'the URL is not a wss address with a host',
            self::NotReady => 'there is no connection ready to send on',
            self::BadPayload => 'what was to be sent is not JSON',
            self::Oversized => 'what was to be sent is longer than the platform takes',
            self::Reserved => 'the session sends that itself',
            self::Limited => "sending more now would pass the platform's rate limit",
        };
    }
}
