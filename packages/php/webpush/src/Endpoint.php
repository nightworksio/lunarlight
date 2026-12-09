<?php

declare(strict_types=1);

namespace Lunarlight\WebPush;

use Lunarlight\Http\Base;
use Lunarlight\Http\BaseError;
use Lunarlight\Http\Plain;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use SensitiveParameter;

/**
 * A subscription's URL as the browser handed it out: where its pushes are posted.
 *
 * It is a URL from a stranger that the application posts to on its own, so it is read within
 * {@see Endpoint::MOST_BYTES} and taken only over `https`, with a host and no login or fragment, as
 * `nightworksio/lunarlight-http` reads an endpoint. Which push services a caller trusts is the
 * caller's to say, by the {@see Endpoint::host()}. A dump shows its origin and not the rest, which
 * is a capability to push to one person's browser.
 */
final readonly class Endpoint
{
    /** The most bytes an endpoint is read from: twice the longest a push service hands out. */
    public const int MOST_BYTES = 2048;

    private const string HTTPS = 'https://';

    private function __construct(private Base $base) {}

    /**
     * The endpoint `text`.
     *
     * @throws WebPushError as `endpoint` where it is longer than {@see Endpoint::MOST_BYTES}, or not
     *                      an `https` URL with a host and no login or fragment
     */
    public static function of(#[SensitiveParameter] string $text): self
    {
        if (\strlen($text) > self::MOST_BYTES) {
            throw new WebPushError(Kind::Endpoint);
        }
        try {
            return new self(Base::endpoint($text, Plain::Refused));
        } catch (BaseError) {
            throw new WebPushError(Kind::Endpoint);
        }
    }

    /**
     * Its origin, as a VAPID token's `aud` names it: `https://`, the host in lower case, and a port
     * that is not 443.
     */
    public function origin(): string
    {
        return $this->base->origin();
    }

    /**
     * Its host in lower case, without its port, an IPv6 literal in its brackets: what a caller
     * checks against the push services it trusts.
     */
    public function host(): string
    {
        $authority = substr($this->origin(), \strlen(self::HTTPS));
        // An IPv6 literal is in brackets, and its colons are no port's.
        $bracket = strpos($authority, ']');

        return $bracket === false ? explode(':', $authority)[0] : substr($authority, 0, $bracket + 1);
    }

    /** The endpoint as it was given, for the client that posts to it. */
    public function expose(): string
    {
        return $this->base->asStr();
    }

    /**
     * @internal The URL a request is sent to, as it was given: its origin plain and the rest a
     * secret where it starts with its origin as the origin is written, and the whole a secret where
     * it does not, as where its host is written in capitals.
     */
    public function url(): SecretText
    {
        $text = $this->expose();
        $origin = $this->origin();

        return str_starts_with($text, $origin)
            ? SecretText::of($origin)->thenSecret(Secret::of(substr($text, \strlen($origin))))
            : SecretText::of(Secret::of($text));
    }

    /** @return array{origin: string, path: string} */
    public function __debugInfo(): array
    {
        return ['origin' => $this->origin(), 'path' => '[REDACTED]'];
    }
}
