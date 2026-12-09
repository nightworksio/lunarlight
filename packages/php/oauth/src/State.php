<?php

declare(strict_types=1);

namespace Lunarlight\OAuth;

use LogicException;
use Lunarlight\Crypto\Base64Url;
use Lunarlight\Secret\Secret;
use Random\Randomizer;
use SensitiveParameter;

/**
 * The value a client sends with a browser and expects it back with, so that an answer it did not
 * ask for is refused (RFC 6749, section 10.12).
 *
 * It is compared in time that does not depend on where two differ, and is shown as a secret.
 */
final readonly class State
{
    /**
     * The most characters of a state. RFC 6749 sets none; one longer than this is no nonce but
     * something carried through the browser, which belongs in the client's own session.
     */
    public const int MOST_STATE_CHARS = 512;

    private function __construct(private Secret $secret) {}

    /**
     * A state of {@see Verifier::DRAWN_BYTES} drawn from `random`, the operating system's source
     * where none is given, in base64url.
     *
     * @throws Failure {@see Reason::Unrandom} where `random` has no bytes to give
     */
    public static function drawn(?Randomizer $random = null): self
    {
        return self::fromBytes(Verifier::draw($random));
    }

    /**
     * The state that writes `bytes`, {@see Verifier::DRAWN_BYTES} of them, in base64url.
     *
     * @throws Failure {@see Reason::Setting} where there are not that many bytes
     */
    public static function fromBytes(#[SensitiveParameter] string $bytes): self
    {
        if (\strlen($bytes) !== Verifier::DRAWN_BYTES) {
            throw new Failure(Reason::Setting);
        }

        return new self(Secret::of(Base64Url::encoded($bytes)));
    }

    /**
     * `text`, as a state: one the client keeps for itself.
     *
     * @throws Failure {@see Reason::Setting} where it is empty, longer than
     *                 {@see State::MOST_STATE_CHARS}, or holds a character outside printable ASCII and
     *                 the space (RFC 6749, appendix A.5)
     */
    public static function of(Secret $text): self
    {
        if (preg_match('/^[\x20-\x7e]{1,' . self::MOST_STATE_CHARS . '}$/D', $text->expose()) !== 1) {
            throw new Failure(Reason::Setting);
        }

        return new self($text);
    }

    /** The state, for the URL it is sent in. */
    public function secret(): Secret
    {
        return $this->secret;
    }

    /** Whether `returned` is this state. */
    public function is(#[SensitiveParameter] string $returned): bool
    {
        return hash_equals($this->secret->expose(), $returned);
    }

    /** @return array{secret: string} its redaction, never the state */
    public function __debugInfo(): array
    {
        return ['secret' => $this->secret->redacted()];
    }

    /** @return never */
    public function __serialize(): array
    {
        throw new LogicException('a state is not serialised: expose its secret where it has to be sent');
    }

    /** @param array<mixed> $data */
    public function __unserialize(#[SensitiveParameter] array $data): never
    {
        throw new LogicException(
            'a state is not unserialised: make it with State::drawn, State::fromBytes or State::of',
        );
    }
}
