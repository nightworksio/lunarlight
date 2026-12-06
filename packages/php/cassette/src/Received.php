<?php

declare(strict_types=1);

namespace Lunarlight\Cassette;

use SensitiveParameter;
use SensitiveParameterValue;

/**
 * A response, as the client of the code under test hands it on.
 *
 * What issues a credential issues it in a header or the body, so both are held in a
 * `SensitiveParameterValue` and read through their methods: dumping a response, `var_export` and
 * a cast to an array among the ways, shows a header by its name and the body by its length.
 */
final readonly class Received
{
    private SensitiveParameterValue $headers;

    private SensitiveParameterValue $body;

    /**
     * @param list<array{string, string}> $headers each header as its name and its value, in order
     * @param ?string $body every byte of the body, or null where the client did not keep it: it
     *                      was longer than the client reads
     */
    public function __construct(
        public int $status,
        #[SensitiveParameter]
        array $headers = [],
        #[SensitiveParameter]
        ?string $body = '',
    ) {
        $this->headers = new SensitiveParameterValue($headers);
        $this->body = new SensitiveParameterValue($body);
    }

    /** @return list<array{string, string}> each header as its name and its value, in order */
    public function headers(): array
    {
        /** @var list<array{string, string}> */
        return $this->headers->getValue();
    }

    /** Every byte of the body, or null where the client did not keep it: it was longer than the client reads. */
    public function body(): ?string
    {
        /** @var ?string */
        return $this->body->getValue();
    }

    /** @return array{status: int, headers: list<string>, body: string} */
    public function __debugInfo(): array
    {
        $body = $this->body();

        return [
            'status' => $this->status,
            'headers' => array_column($this->headers(), 0),
            'body' => $body === null ? 'not kept' : \strlen($body) . ' bytes',
        ];
    }
}
