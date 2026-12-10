<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Slack;

use JsonSerializable;
use Lunarlight\Bytes\Text;
use SensitiveParameter;
use SensitiveParameterValue;
use Stringable;

/**
 * One delivery Slack made over the connection, which the caller acknowledges by its id within
 * three seconds, or Slack delivers it again.
 *
 * The payload is the JSON Slack wrote, as it wrote it. It holds whatever the delivery carries, a
 * `response_url` that answers as the app among it, so its string, its JSON and a dump of it show
 * its length and never what it says. It is held in a `SensitiveParameterValue`, which neither
 * `var_export` nor a cast to an array reads into, and an envelope is not serialised.
 */
final readonly class Envelope implements JsonSerializable, Stringable
{
    /** The payload, out of every dump's reach. */
    private SensitiveParameterValue $payload;

    /** @internal */
    public function __construct(
        #[SensitiveParameter]
        private string $id,
        private string $kind,
        #[SensitiveParameter]
        string $payload,
        private bool $accepts,
        private int $attempt,
        private ?string $reason,
    ) {
        $this->payload = new SensitiveParameterValue($payload);
    }

    /** The id the acknowledgement names. */
    public function id(): string
    {
        return $this->id;
    }

    /** What it delivers: `events_api`, `slash_commands`, `interactive`, or a kind Slack adds. */
    public function kind(): string
    {
        return $this->kind;
    }

    /** The payload, the JSON Slack wrote, or `null` where it wrote none. */
    public function payload(): string
    {
        /** @var string */
        return $this->payload->getValue();
    }

    /** Whether the acknowledgement may carry an answer, as for a slash command. */
    public function acceptsResponsePayload(): bool
    {
        return $this->accepts;
    }

    /**
     * How many times Slack delivered it before, unacknowledged: 0 for the first delivery. A caller
     * that acted on an earlier delivery does not act again.
     */
    public function retryAttempt(): int
    {
        return $this->attempt;
    }

    /** Why Slack delivered it again, where it did. */
    public function retryReason(): ?string
    {
        return $this->reason;
    }

    /** It with its payload shown by its length, as the crate's `Debug` writes it. */
    public function __toString(): string
    {
        return 'Envelope { id: ' . Text::debugQuoted($this->id) . ', kind: ' . Text::debugQuoted($this->kind)
            . ', payload: ' . \strlen($this->payload()) . ' bytes, accepts_response_payload: '
            . ($this->accepts ? 'true' : 'false')
            . ", retry_attempt: {$this->attempt}, retry_reason: "
            . ($this->reason === null ? 'None' : 'Some(' . Text::debugQuoted($this->reason) . ')') . ' }';
    }

    /**
     * It with its payload shown by its length.
     *
     * @return array{
     *     id: string,
     *     kind: string,
     *     payload: string,
     *     acceptsResponsePayload: bool,
     *     retryAttempt: int,
     *     retryReason: ?string,
     * }
     */
    public function jsonSerialize(): array
    {
        return [
            'id' => $this->id,
            'kind' => $this->kind,
            'payload' => \strlen($this->payload()) . ' bytes',
            'acceptsResponsePayload' => $this->accepts,
            'retryAttempt' => $this->attempt,
            'retryReason' => $this->reason,
        ];
    }

    /**
     * It with its payload shown by its length.
     *
     * @return array{
     *     id: string,
     *     kind: string,
     *     payload: string,
     *     acceptsResponsePayload: bool,
     *     retryAttempt: int,
     *     retryReason: ?string,
     * }
     */
    public function __debugInfo(): array
    {
        return $this->jsonSerialize();
    }
}
