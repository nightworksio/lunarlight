<?php

declare(strict_types=1);

namespace Lunarlight\Webhook;

use SensitiveParameter;
use SensitiveParameterValue;

/**
 * How a delivery was sent, for the vendors whose signature covers it.
 *
 * The scheme, the host and the path are the ones the vendor was given, and not put together
 * from the request: behind a proxy the two differ, and a `Host` header is written by whoever
 * sends the request. The query is the request's own, as it came, because a vendor may add to
 * it.
 *
 * Nothing shows the URL, because a webhook's URL often has a secret in it.
 */
final readonly class Sent
{
    private SensitiveParameterValue $url;

    /** A delivery sent with `method`, in capitals, to `url`. */
    public function __construct(#[SensitiveParameter] public string $method, #[SensitiveParameter] string $url)
    {
        $this->url = new SensitiveParameterValue($url);
    }

    /** The address, with whatever is in it. */
    public function expose(): string
    {
        $url = $this->url->getValue();
        \assert(\is_string($url));

        return $url;
    }
}
