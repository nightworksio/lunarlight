<?php

declare(strict_types=1);

namespace Lunarlight\OAuth;

use LogicException;
use Lunarlight\Crypto\Base64Url;
use Lunarlight\Secret\Secret;
use Random\Randomizer;
use SensitiveParameter;
use Throwable;

/**
 * The proof key a client keeps for one authorization code (RFC 7636): it sends the
 * {@see Verifier::challenge()} with the browser, and the verifier itself with the code, so a code
 * that was intercepted cannot be exchanged by whoever intercepted it.
 *
 * It is a secret until the code is exchanged, and is shown as one.
 */
final readonly class Verifier
{
    /**
     * The bytes a verifier and a state are drawn from: 32, as RFC 7636 asks of a verifier in
     * section 4.1, which base64url writes as 43 characters.
     */
    public const int DRAWN_BYTES = 32;

    /** The most characters of a verifier (RFC 7636, section 4.1). */
    public const int MOST_VERIFIER_CHARS = 128;

    /** The fewest characters of a verifier (RFC 7636, section 4.1). */
    private const int FEWEST = 43;

    private function __construct(private Secret $secret) {}

    /**
     * A verifier of {@see Verifier::DRAWN_BYTES} drawn from `random`, the operating system's
     * source where none is given.
     *
     * @throws Failure {@see Reason::Unrandom} where `random` has no bytes to give
     */
    public static function drawn(?Randomizer $random = null): self
    {
        return self::fromBytes(self::draw($random));
    }

    /**
     * The verifier that writes `bytes`, {@see Verifier::DRAWN_BYTES} of them, in base64url, as RFC
     * 7636 asks in section 4.1.
     *
     * @throws Failure {@see Reason::Setting} where there are not that many bytes
     */
    public static function fromBytes(#[SensitiveParameter] string $bytes): self
    {
        if (\strlen($bytes) !== self::DRAWN_BYTES) {
            throw new Failure(Reason::Setting);
        }

        return new self(Secret::of(Base64Url::encoded($bytes)));
    }

    /**
     * `text`, as a verifier.
     *
     * @throws Failure {@see Reason::Setting} where it is shorter than 43 or longer than
     *                 {@see Verifier::MOST_VERIFIER_CHARS} characters, or holds a character other
     *                 than an ASCII letter, a digit, `-`, `.`, `_` or `~`
     */
    public static function of(Secret $text): self
    {
        $written = $text->expose();
        $fits = \strlen($written) >= self::FEWEST && \strlen($written) <= self::MOST_VERIFIER_CHARS;
        if (!$fits || preg_match('/^[A-Za-z0-9._~-]*$/D', $written) !== 1) {
            throw new Failure(Reason::Setting);
        }

        return new self($text);
    }

    /**
     * The challenge sent with the browser: the SHA-256 of the verifier in base64url, for the method
     * `S256`. The method `plain`, which sends the verifier itself, is not made here: it protects
     * nothing a challenge does not.
     */
    public function challenge(): string
    {
        return Base64Url::encoded(hash('sha256', $this->secret->expose(), true));
    }

    /** The verifier, for the token request that exchanges the code. */
    public function secret(): Secret
    {
        return $this->secret;
    }

    /**
     * {@see Verifier::DRAWN_BYTES} from `random`.
     *
     * @throws Failure {@see Reason::Unrandom}
     *
     * @internal
     */
    public static function draw(?Randomizer $random): string
    {
        try {
            return ($random ?? new Randomizer())->getBytes(self::DRAWN_BYTES);
        } catch (Throwable) {
            throw new Failure(Reason::Unrandom);
        }
    }

    /** @return array{secret: string} its redaction, never the verifier */
    public function __debugInfo(): array
    {
        return ['secret' => $this->secret->redacted()];
    }

    /** @return never */
    public function __serialize(): array
    {
        throw new LogicException('a verifier is not serialised: expose its secret where it has to be sent');
    }

    /** @param array<mixed> $data */
    public function __unserialize(#[SensitiveParameter] array $data): never
    {
        throw new LogicException(
            'a verifier is not unserialised: make it with Verifier::drawn, Verifier::fromBytes or Verifier::of',
        );
    }
}
