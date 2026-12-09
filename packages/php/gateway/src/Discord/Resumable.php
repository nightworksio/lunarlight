<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Discord;

use JsonSerializable;
use LogicException;
use Lunarlight\Bytes\Text;
use Lunarlight\Gateway\GatewayError;
use Lunarlight\Gateway\Internal\Address;
use Lunarlight\Gateway\Kind;
use Lunarlight\Http\Url;
use Lunarlight\Secret\Secret;
use SensitiveParameter;
use Stringable;
use ValueError;

/**
 * What a session needs to be taken up again, by this process or another: the session Discord took
 * up, the last sequence number it gave, and where it said to resume.
 *
 * The session id is a credential of sorts: with the token, it takes over the session and every
 * event Discord holds for it. So it is held as a {@see Secret}, and its string, its JSON and a dump
 * of it show it redacted, and it is not serialised: a caller that stores it writes each part, the
 * id by `expose`, and keeps it as it keeps the token.
 */
final readonly class Resumable implements JsonSerializable, Stringable
{
    private ?Url $url;

    /**
     * The session `sessionId`, whose last sequence number is `sequence`, to be resumed at `url`, or
     * at the gateway where it is null.
     *
     * @throws GatewayError {@see Kind::BadUrl} where `url` is not a `wss` URL with a host and no login
     * @throws ValueError where `sequence` is below 0
     */
    public function __construct(
        #[SensitiveParameter]
        private Secret $sessionId,
        private int $sequence,
        #[SensitiveParameter]
        ?string $url = null,
    ) {
        if ($sequence < 0) {
            throw new ValueError("the sequence is a count, not {$sequence}");
        }
        $this->url = $url === null ? null : Address::wss($url);
    }

    /** The session Discord took up. */
    public function sessionId(): Secret
    {
        return $this->sessionId;
    }

    /** The last sequence number Discord gave. */
    public function sequence(): int
    {
        return $this->sequence;
    }

    /** Where Discord said to resume, where it said so somewhere the session would go. */
    public function url(): ?string
    {
        return $this->url?->href();
    }

    /** @internal Where Discord said to resume, read. */
    public function address(): ?Url
    {
        return $this->url;
    }

    /** It with its session id redacted, written as the Rust crate's `Debug` writes it. */
    public function __toString(): string
    {
        $url = $this->url();

        return "Resumable { id: {$this->sessionId->redacted()}, sequence: {$this->sequence}, url: "
            . ($url === null ? 'None' : 'Some(' . Text::debugQuoted($url) . ')') . ' }';
    }

    /**
     * It with its session id redacted: it is not written out whole by accident.
     *
     * @return array{sessionId: string, sequence: int, url: ?string}
     */
    public function jsonSerialize(): array
    {
        return ['sessionId' => $this->sessionId->redacted(), 'sequence' => $this->sequence, 'url' => $this->url()];
    }

    /**
     * It with its session id redacted.
     *
     * @return array{sessionId: string, sequence: int, url: ?string}
     */
    public function __debugInfo(): array
    {
        return $this->jsonSerialize();
    }

    /**
     * It is not serialised, which would write the session id out whole.
     *
     * @return never
     */
    public function __serialize(): array
    {
        throw new LogicException('a resumable session is not serialised: write each part, the session id by expose()');
    }

    /** @param array<mixed> $data */
    public function __unserialize(#[SensitiveParameter] array $data): never
    {
        throw new LogicException('a resumable session is not unserialised: make one from its parts');
    }
}
