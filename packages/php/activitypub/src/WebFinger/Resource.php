<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\WebFinger;

use Lunarlight\ActivityPub\ActivityPubError;
use Lunarlight\Http\Url;
use SensitiveParameter;

/** What WebFinger is asked about: an account, or a URL such as an actor's id, and its host. */
final readonly class Resource
{
    private function __construct(
        /** The account, where it is one. */
        public ?Account $account,
        /** The URL, as it is written, where it is one. */
        #[SensitiveParameter]
        public ?string $url,
        /** The host it is asked of, in lower case, with any port. */
        #[SensitiveParameter]
        public string $host,
        #[SensitiveParameter]
        private string $uri,
    ) {}

    /** The resource `account` is. */
    public static function ofAccount(Account $account): self
    {
        return new self($account, null, $account->host, $account->uri());
    }

    /**
     * The resource `text` names: a URL where it is an `https:` or `http:` one on a host name, and
     * an account otherwise, as {@see Account::parse()} reads it. Anything else is refused as
     * `bad_resource`.
     */
    public static function parse(#[SensitiveParameter] string $text): self
    {
        if (\strlen($text) > Account::MOST_RESOURCE) {
            throw new ActivityPubError('bad_resource');
        }
        $lower = strtolower($text);
        $scheme = str_starts_with($lower, 'https://')
            ? 'https://'
            : (str_starts_with($lower, 'http://') ? 'http://' : null);
        if ($scheme === null) {
            return self::ofAccount(Account::parse($text));
        }
        // The URL parser reads `https:///x` as `https://x/`, so a host is taken only where it is
        // written where a host goes.
        $rest = substr($text, \strlen($scheme));
        $url = str_starts_with($rest, '/') || str_starts_with($rest, '\\') ? null : Url::parse($text);
        if ($url === null || !$url->named || $url->user !== '' || $url->password->expose() !== '') {
            throw new ActivityPubError('bad_resource');
        }
        $host = $url->port === null ? $url->host : "{$url->host}:{$url->port}";

        return new self(null, $text, $host, $text);
    }

    /** The URI a JRD names it by. */
    public function uri(): string
    {
        return $this->uri;
    }
}
