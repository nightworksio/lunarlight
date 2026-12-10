<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use LogicException;
use Lunarlight\Bytes\Json;
use Lunarlight\Secret\Secret;
use SensitiveParameter;
use SensitiveParameterValue;
use Throwable;

/**
 * A JSON Web Signature in its compact form (RFC 7515, section 7.1), read and found in its form: its
 * header, its payload and its signature, and what the signature is made over.
 *
 * A token is three parts in base64url, joined by dots. It is read within a bound, in exactly three
 * parts, each in the one spelling of base64url JWS writes, and its header is a JSON object whose
 * `kid`, where it has one, is text (section 4.1.4). The
 * algorithm is the header's `alg`, taken only where the caller accepts it, and a header that marks
 * a member as critical asks for an extension not understood here (section 4.1.11). The key is the
 * one the header's `kid` names in a {@see JwkSet}, or with no `kid` the only key the set holds, and
 * it has to fit the algorithm. A signature longer than the longest any algorithm makes is no
 * signature, which is told once the key is, so that a key that cannot be used is said first.
 *
 * A token is a bearer's credential and its payload is often personal, so a dump shows the algorithm
 * and the key it names, and nothing else, and it is not serialised.
 */
final readonly class Compact
{
    /**
     * The most bytes a token is read from, unless the caller says otherwise: room for a header, the
     * claims of any token an issuer hands out, and the longest signature.
     */
    public const int MOST_COMPACT_BYTES = 16 * 1024;

    /** The most bytes of a signature: one by the longest RSA key, longer than any other algorithm's. */
    public const int MOST_SIGNATURE_BYTES = PublicKey::MOST_RSA_BITS / 8;

    /**
     * The header, what the signature is made over, the payload and the signature, by those names,
     * held where neither `var_export` nor a cast to an array reads them.
     */
    private SensitiveParameterValue $parts;

    /** @param array<mixed> $header */
    private function __construct(
        #[SensitiveParameter]
        array $header,
        #[SensitiveParameter]
        string $signed,
        #[SensitiveParameter]
        string $payload,
        #[SensitiveParameter]
        string $signature,
    ) {
        $this->parts = new SensitiveParameterValue([
            'header' => $header,
            'signed' => $signed,
            'payload' => $payload,
            'signature' => $signature,
        ]);
    }

    /**
     * The token `token`, of at most `most` bytes.
     *
     * @throws JwsError of {@see JwsReason::Malformed} where it is longer, is not three parts each in
     *                  base64url without padding, or has a header that is not a JSON object or whose
     *                  `kid` is there and not text
     */
    public static function read(#[SensitiveParameter] string $token, int $most = self::MOST_COMPACT_BYTES): self
    {
        // The length is asked first, so a token of millions of dots is never cut into its parts.
        if (\strlen($token) > $most) {
            throw new JwsError(JwsReason::Malformed);
        }
        $parts = explode('.', $token);
        if (\count($parts) !== 3) {
            throw new JwsError(JwsReason::Malformed);
        }
        // A plain loop, so that no frame of a callback holds a part where a stack trace shows it.
        $decoded = [];
        foreach ($parts as $part) {
            $decoded[] = Base64Url::decoded($part) ?? throw new JwsError(JwsReason::Malformed);
        }
        $header = Json::object($decoded[0]);
        // A key is named by text alone: a `kid` of another type names no key, and is not read as
        // naming none.
        if ($header === null || (\array_key_exists('kid', $header) && !\is_string($header['kid']))) {
            throw new JwsError(JwsReason::Malformed);
        }

        return new self($header, "{$parts[0]}.{$parts[1]}", $decoded[1], $decoded[2]);
    }

    /** What the signature is made over: the header and the payload as they were presented, and the dot between them. */
    public function signingInput(): string
    {
        return $this->part('signed');
    }

    /** The header's member `name`, where it is text. */
    public function member(string $name): ?string
    {
        $value = $this->parts()['header'][$name] ?? null;

        return \is_string($value) ? $value : null;
    }

    /** The key the header names, its `kid`, where it names one. */
    public function keyId(): ?string
    {
        return $this->member('kid');
    }

    /** The payload's bytes. */
    public function payload(): string
    {
        return $this->part('payload');
    }

    /** The signature's bytes. */
    public function signature(): string
    {
        return $this->part('signature');
    }

    /**
     * The claims the token makes of itself, its payload as a JSON object, read without its signature
     * checked: for a party that hands a token on and has to know what it says of itself first, such
     * as which audience it names. Nothing it says is taken on its word here: whoever the token is for
     * checks its signature. A token with no signature at all is not taken for one.
     *
     * @return array<mixed>
     *
     * @throws JwsError of {@see JwsReason::Malformed} where the signature is empty or the payload is
     *                  not a JSON object
     */
    public function unverifiedClaims(): array
    {
        $claims = $this->signature() === '' ? null : Json::object($this->payload());

        return $claims ?? throw new JwsError(JwsReason::Malformed);
    }

    /**
     * The algorithm the header names, where it is one of `accepted` and the header marks no member
     * as critical. It is asked before a key is looked for, so that no token chooses how it is
     * checked. A name is read as {@see Algorithm::fromJws()} reads it.
     *
     * @param list<Algorithm> $accepted
     *
     * @throws JwsError of {@see JwsReason::Algorithm} where the header names no algorithm, one that is
     *                  not accepted, or has a `crit`
     */
    public function algorithm(#[SensitiveParameter] array $accepted): Algorithm
    {
        $named = $this->member('alg');
        $algorithm = $named === null ? null : Algorithm::fromJws($named);
        if (\array_key_exists('crit', $this->parts()['header'])
            || $algorithm === null
            || !\in_array($algorithm, $accepted, true)
        ) {
            throw new JwsError(JwsReason::Algorithm);
        }

        return $algorithm;
    }

    /**
     * The key of `keys` the token is checked with under `algorithm`: the one its `kid` names, or with
     * no `kid` the only key the set holds.
     *
     * @throws JwsError of {@see JwsReason::UnknownKey} where the set holds no key by that id, or with
     *                  no id holds other than one key; of {@see JwsReason::UnusableKey} where the id
     *                  names a member the set passed over; and of {@see JwsReason::UnfitKey} where the
     *                  key does not fit `algorithm`
     */
    public function key(JwkSet $keys, Algorithm $algorithm): Jwk
    {
        $id = $this->keyId();
        $key = $id === null ? $keys->only() : $keys->find($id);
        if ($key === null) {
            throw new JwsError($id !== null && $keys->skips($id) ? JwsReason::UnusableKey : JwsReason::UnknownKey);
        }

        return $key->fits($algorithm) ? $key : throw new JwsError(JwsReason::UnfitKey);
    }

    /**
     * That the token's signature is `key`'s under `algorithm`, as `verify` checks it.
     *
     * @param callable(Algorithm, SharedKey|PublicKey, string, string): bool $verify whether a
     *                                                                               signature of a
     *                                                                               message holds, as
     *                                                                               an implementation
     *                                                                               of the ports
     *                                                                               checks it; it
     *                                                                               throws to refuse
     *                                                                               the key
     *
     * @throws JwsError of {@see JwsReason::UnfitKey} where the key does not fit the algorithm, of
     *                  {@see JwsReason::Malformed} where the signature is longer than
     *                  {@see self::MOST_SIGNATURE_BYTES}, of {@see JwsReason::UnusableKey} where
     *                  `verify` throws, and of {@see JwsReason::WrongSignature} where the signature
     *                  does not hold
     */
    public function verify(callable $verify, Algorithm $algorithm, Jwk $key): void
    {
        if (!$key->fits($algorithm)) {
            throw new JwsError(JwsReason::UnfitKey);
        }
        $signature = $this->signature();
        if (\strlen($signature) > self::MOST_SIGNATURE_BYTES) {
            throw new JwsError(JwsReason::Malformed);
        }
        try {
            $holds = $verify($algorithm, $key->verifying(), $this->signingInput(), $signature);
        } catch (Throwable) {
            throw new JwsError(JwsReason::UnusableKey);
        }
        if (!$holds) {
            throw new JwsError(JwsReason::WrongSignature);
        }
    }

    /**
     * The part `name` of the token.
     *
     * @param 'signed'|'payload'|'signature' $name
     */
    private function part(string $name): string
    {
        return $this->parts()[$name];
    }

    /**
     * What {@see Compact::$parts} keeps: the header, as its JSON object reads, and each part.
     *
     * @return array{header: array<mixed>, signed: string, payload: string, signature: string}
     */
    private function parts(): array
    {
        /** @var array{header: array<mixed>, signed: string, payload: string, signature: string} */
        return $this->parts->getValue();
    }

    /**
     * What a dump shows: the algorithm and the key the header names, and nothing the token says.
     *
     * @return array<string, ?string>
     */
    public function __debugInfo(): array
    {
        return ['alg' => $this->member('alg'), 'kid' => $this->keyId(), 'payload' => Secret::REDACTED];
    }

    /**
     * A token is not serialised: it is a bearer's credential.
     *
     * @return never
     */
    public function __serialize(): array
    {
        throw new LogicException('a token is not serialised: it is a bearer\'s credential');
    }

    /**
     * Nor is one made from a serialised text, which could say anything at all.
     *
     * @param array<mixed> $data
     */
    public function __unserialize(#[SensitiveParameter] array $data): never
    {
        throw new LogicException('a token is not made from a serialised text');
    }
}
