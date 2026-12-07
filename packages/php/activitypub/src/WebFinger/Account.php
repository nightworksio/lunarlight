<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\WebFinger;

use Lunarlight\ActivityPub\ActivityPubError;
use Lunarlight\Http\HostName;
use SensitiveParameter;

/** An account: a user at a host, as `acct:` URIs (RFC 7565) write one. */
final readonly class Account
{
    /** The most bytes of a resource read: an account or a URL that names an actor is far shorter. */
    public const int MOST_RESOURCE = 2048;

    private function __construct(
        /** The user, as it is written. */
        #[SensitiveParameter]
        public string $user,
        /** The host, in lower case, with any port. */
        #[SensitiveParameter]
        public string $host,
    ) {}

    /**
     * The account `text` names: `acct:user@host`, `@user@host` as it is written in a post, or
     * `user@host`. The host is a host name, with any port, and is read in lower case; the user is
     * kept as it is written. Anything else is refused as `bad_resource`.
     */
    public static function parse(#[SensitiveParameter] string $text): self
    {
        if (\strlen($text) > self::MOST_RESOURCE) {
            throw new ActivityPubError('bad_resource');
        }
        $bare = match (true) {
            str_starts_with($text, 'acct:') => substr($text, 5),
            str_starts_with($text, '@') => substr($text, 1),
            default => $text,
        };
        $at = strrpos($bare, '@');
        $user = $at === false ? '' : substr($bare, 0, $at);
        $host = $at === false ? '' : substr($bare, $at + 1);
        $plain = preg_match('/^[!-~]+$/D', $user) === 1 && strpbrk($user, '"#/<>?@[\]^`{|}') === false;
        if (!$plain || !self::writtenHost($host)) {
            throw new ActivityPubError('bad_resource');
        }

        return new self($user, strtolower($host));
    }

    /** The account as an `acct:` URI. */
    public function uri(): string
    {
        return "acct:{$this->user}@{$this->host}";
    }

    /** Whether `host` is a host name, with any port of digits. */
    private static function writtenHost(#[SensitiveParameter] string $host): bool
    {
        $colon = strrpos($host, ':');
        $name = $colon === false ? $host : substr($host, 0, $colon);
        $port = $colon === false ? null : substr($host, $colon + 1);

        return ($port === null || preg_match('/^[0-9]{1,5}$/D', $port) === 1) && HostName::is($name);
    }
}
