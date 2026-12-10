<?php

declare(strict_types=1);

namespace Lunarlight\WebPush;

use JsonSerializable;
use SensitiveParameter;
use SensitiveParameterValue;

/**
 * What is pushed: a payload, or none to wake the service worker alone, how long the push service
 * keeps it for a browser that is away, its {@see Urgency}, the {@see Topic} that replaces a message
 * waiting under the same one, and padding that hides its length.
 *
 * A dump shows the payload by its length alone, since what a caller sends is its own: the payload
 * is kept in a `SensitiveParameterValue`, so neither `var_export`, a cast to an array, `serialize`
 * nor `json_encode` shows it, and {@see Message::payload()} reads it.
 */
final readonly class Message implements JsonSerializable
{
    /** The longest TTL a push service reads, in seconds: RFC 8030 has it take anything longer as this. */
    public const int MOST_TTL = 1 << 31;

    /** What is pushed, where there is a payload, out of every dump's reach. */
    private SensitiveParameterValue $payload;

    private function __construct(
        #[SensitiveParameter]
        ?string $payload,
        /** How long the push service keeps it, in seconds. */
        public int $ttl,
        public Urgency $urgency = Urgency::Normal,
        public ?Topic $topic = null,
        /** How many zero bytes are sealed after the payload. */
        public int $padding = 0,
    ) {
        $this->payload = new SensitiveParameterValue($payload);
    }

    /** The message `payload`, kept `ttl` seconds. */
    public static function of(#[SensitiveParameter] string $payload, int $ttl): self
    {
        return new self($payload, $ttl);
    }

    /** A message without a payload, kept `ttl` seconds: it wakes the service worker, and carries no body. */
    public static function wake(int $ttl): self
    {
        return new self(null, $ttl);
    }

    /** What is pushed, where there is a payload. */
    public function payload(): ?string
    {
        /** @var ?string */
        return $this->payload->getValue();
    }

    /** The same message at `urgency`. */
    public function withUrgency(Urgency $urgency): self
    {
        return new self($this->payload(), $this->ttl, $urgency, $this->topic, $this->padding);
    }

    /** The same message under `topic`. */
    public function withTopic(Topic $topic): self
    {
        return new self($this->payload(), $this->ttl, $this->urgency, $topic, $this->padding);
    }

    /** The same message with `padding` zero bytes after its payload, so its length says less. */
    public function padded(int $padding): self
    {
        return new self($this->payload(), $this->ttl, $this->urgency, $this->topic, $padding);
    }

    /** @return array{payload: ?int, ttl: int, urgency: string, topic: ?string, padding: int} */
    public function __debugInfo(): array
    {
        $payload = $this->payload();

        return [
            'payload' => $payload === null ? null : \strlen($payload),
            'ttl' => $this->ttl,
            'urgency' => $this->urgency->value,
            'topic' => $this->topic?->text,
            'padding' => $this->padding,
        ];
    }

    /**
     * What `json_encode` writes: what a dump shows, the payload by its length alone.
     *
     * @return array{payload: ?int, ttl: int, urgency: string, topic: ?string, padding: int}
     */
    public function jsonSerialize(): array
    {
        return $this->__debugInfo();
    }
}
