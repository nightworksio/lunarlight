<?php

declare(strict_types=1);

namespace Lunarlight\Cassette;

use SensitiveParameter;
use SensitiveParameterValue;

/**
 * A response, as the client handed it to the code that called it.
 *
 * What issues a credential issues it in a header, such as `Set-Cookie`, so the headers are held
 * in a `SensitiveParameterValue` and read through {@see Answered::headers()}, as its
 * {@see Body} holds its bytes: dumping a response, `var_export` and a cast to an array among the
 * ways, shows a header by its name and the body by its length.
 */
final readonly class Answered
{
    private SensitiveParameterValue $headers;

    /** @param list<array{string, string}> $headers each header that was kept, as its name and its value, in order */
    public function __construct(
        public int $status,
        #[SensitiveParameter]
        array $headers,
        private Body $body,
    ) {
        $this->headers = new SensitiveParameterValue($headers);
    }

    /** @return list<array{string, string}> each header that was kept, as its name and its value, in order */
    public function headers(): array
    {
        /** @var list<array{string, string}> */
        return $this->headers->getValue();
    }

    public function body(): Body
    {
        return $this->body;
    }

    /** Whether `other` is the same response. */
    public function sameAs(self $other): bool
    {
        return $this->status === $other->status && $this->headers() === $other->headers()
            && $this->body->sameAs($other->body);
    }

    /** @return array{status: int, headers: list<string>, body: Body} */
    public function __debugInfo(): array
    {
        return ['status' => $this->status, 'headers' => array_column($this->headers(), 0), 'body' => $this->body];
    }
}
