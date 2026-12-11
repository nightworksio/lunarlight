<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use InvalidArgumentException;
use Lunarlight\Bytes\Lists;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use SensitiveParameter;
use SensitiveParameterValue;

/**
 * One request, as a value: nothing here sends it, so the caller hands it to its own client and the
 * answer back to the flow that asked for it.
 *
 * Its URL and its headers are {@see SecretText}, as the Rust crate's are, so a token a URL carries
 * in its path or its query, or a header carries, is not shown where the request is printed, exported
 * or encoded as JSON, and a dump shows its body by its length alone, since what a caller wrote may
 * be in it: the body is held in a `SensitiveParameterValue` and read through
 * {@see Request::body()}, so neither `var_export`, a cast to an array nor `json_encode` reads it,
 * and a request is not serialised. A body that carries a credential, as a form with a client's
 * secret does, is a {@see Secret} besides, as the Rust crate's sealed body is, so that only
 * {@see Request::exposedBody()}, which the client reads, writes it. The client reads at most
 * {@see Request::$mostBytes} of the answer, and hands over a {@see Response} without its body
 * where the answer is longer.
 *
 * No header holds a carriage return or a line feed, in its name or its value: a client that writes
 * it as it is would end the header there, and the rest, which may be what a caller was sent, would
 * be read as a header of its own or as the request's body. Every request is made here, so it is
 * refused here, once, whichever client sends it.
 */
final readonly class Request
{
    /**
     * The most bytes of a response's body a request reads where nothing says otherwise: 32 MiB,
     * more than any API answers and little enough to hold.
     */
    public const int MOST = 32 << 20;

    /** The absolute URL, with each secret in it held as one: a text is taken as wholly plain. */
    public SecretText $url;

    /** The body, out of every dump's reach. */
    private SensitiveParameterValue $body;

    /**
     * @param string $method what it does to the resource, in upper case: `GET`, `POST`
     * @param list<array{string, SecretText}> $headers each name and value, in the order they are sent
     * @param string|Secret|null $body the body, or null where it has none: a {@see Secret} where it
     *                                 carries a credential
     *
     * @throws InvalidArgumentException where a header's name or value holds a carriage return or a
     *                                  line feed
     */
    public function __construct(
        #[SensitiveParameter]
        public string $method,
        #[SensitiveParameter]
        string|SecretText $url,
        #[SensitiveParameter]
        public array $headers = [],
        #[SensitiveParameter]
        string|Secret|null $body = null,
        /** The most bytes of the answer's body that are read. */
        public int $mostBytes = self::MOST,
        /**
         * Whether sending it again changes nothing that sending it once did not, though its method
         * is not `GET` or `HEAD`: only the caller can say so.
         */
        public bool $repeatable = false,
    ) {
        foreach ($headers as [$name, $value]) {
            if (strpbrk($name . $value->expose(), "\r\n") !== false) {
                // Neither is repeated: the value may be a credential, and the name be made of one.
                throw new InvalidArgumentException(
                    'a header holds a carriage return or a line feed, which would end it and start another',
                );
            }
        }
        $this->url = SecretText::of($url);
        $this->body = new SensitiveParameterValue($body);
    }

    /**
     * The same request sending `body`, which is JSON, saying so by its `Content-Type` and asking
     * for JSON back by its `Accept`, each in place of any it carried.
     */
    public function json(#[SensitiveParameter] string $body): self
    {
        $typed = $this->replacing('Content-Type', SecretText::of(MediaType::JSON))
            ->replacing('Accept', SecretText::of(MediaType::JSON));

        return new self($this->method, $this->url, $typed->headers, $body, $this->mostBytes, $this->repeatable);
    }

    /**
     * The same request with the header `name`, in any case, set to `value` alone, after the headers
     * it keeps, as the Rust crate's `Request::replacing` sets it.
     */
    public function replacing(string $name, #[SensitiveParameter] SecretText $value): self
    {
        $headers = array_values(Lists::filter(
            $this->headers,
            static fn(#[SensitiveParameter] array $header): bool => strcasecmp($header[0], $name) !== 0,
        ));
        $headers[] = [$name, $value];

        return new self($this->method, $this->url, $headers, $this->body(), $this->mostBytes, $this->repeatable);
    }

    /**
     * The same request carrying `key` as its `Idempotency-Key`, in place of any it carried, and
     * said to be repeatable: a service that honours the key carries out a request it receives twice
     * once. Whether the service honours it is the caller's to know.
     */
    public function idempotent(IdempotencyKey $key): self
    {
        $keyed = $this->replacing(IdempotencyKey::HEADER, SecretText::of($key->asString()));

        return new self($this->method, $this->url, $keyed->headers, $this->body(), $this->mostBytes, true);
    }

    /** The value of the header `name`, in any case, where it is sent: the first where it is sent more than once. */
    public function header(string $name): ?SecretText
    {
        foreach ($this->headers as [$held, $value]) {
            if (strcasecmp($held, $name) === 0) {
                return $value;
            }
        }

        return null;
    }

    /**
     * Whether it may be sent again where it failed in a way that may pass: it is a `GET` or a
     * `HEAD`, which only read, or it was said to be repeatable. A `POST` may make what it asks for,
     * and sent twice it makes two.
     */
    public function repeats(): bool
    {
        return $this->method === 'GET' || $this->method === 'HEAD' || $this->repeatable;
    }

    /** The body, or null where it has none: a {@see Secret} where it carries a credential. */
    public function body(): string|Secret|null
    {
        /** @var string|Secret|null */
        return $this->body->getValue();
    }

    /**
     * The body as it is sent, a {@see Secret} exposed: for the client that sends the request, and
     * for nothing else.
     */
    public function exposedBody(): ?string
    {
        $body = $this->body();

        return $body instanceof Secret ? $body->expose() : $body;
    }

    /** @return array{method: string, url: string, headers: list<string>, body: string} */
    public function __debugInfo(): array
    {
        return [
            'method' => $this->method,
            'url' => $this->url->redacted(),
            'headers' => Lists::map(
                static fn(#[SensitiveParameter] array $header): string => "{$header[0]}: {$header[1]->redacted()}",
                $this->headers,
            ),
            'body' => $this->body() === null ? 'none' : \strlen((string) $this->exposedBody()) . ' bytes',
        ];
    }
}
