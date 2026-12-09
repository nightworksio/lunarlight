<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use Lunarlight\Secret\Secret;
use SensitiveParameter;
use stdClass;

/**
 * One JSON Web Key (RFC 7517): the key, and what its writer says it is for.
 *
 * A JWK with private members holds a {@see PrivateKey} beside its public key, and one of type
 * `oct` holds a {@see SharedKey}. Either is a secret, so a dump shows the kind and never the key,
 * and the text a private or shared key is read from is the caller's to hold as a secret, which
 * {@see Jwk::readSecret()} takes.
 */
final readonly class Jwk
{
    /**
     * The most lists and objects one may be within, as the Rust crate reads JSON, and one more, as
     * `json_decode` counts.
     */
    private const int DEPTH = 128;

    private function __construct(
        #[SensitiveParameter]
        private ?string $id,
        private ?string $algorithm,
        #[SensitiveParameter]
        private ?string $usage,
        private SharedKey|PublicKey $key,
        private ?PrivateKey $private = null,
    ) {}

    /**
     * The JWK `json` holds.
     *
     * @throws KeyError where `json` is longer than {@see PublicKey::MOST_TEXT_BYTES}, is not a JSON
     *                  object, or is not a key of type `RSA`, `EC` on P-256 or P-384, `OKP` on
     *                  Ed25519, or `oct`, with the members that type requires
     */
    public static function read(#[SensitiveParameter] string $json): self
    {
        return self::text($json, null);
    }

    /**
     * The JWK the secret `json` holds, as a private or shared key is kept. The key is named after
     * the secret.
     *
     * @throws KeyError as {@see Jwk::read()}, with the secret's name
     */
    public static function readSecret(Secret $json): self
    {
        return self::text($json->expose(), $json->name);
    }

    /** The key's id, its `kid`, where it has one. */
    public function id(): ?string
    {
        return $this->id;
    }

    /** The algorithm the key is for, its `alg`, where its writer names one. */
    public function algorithm(): ?string
    {
        return $this->algorithm;
    }

    /** What the key is for, its `use`: `sig` or `enc`, where its writer says. */
    public function usage(): ?string
    {
        return $this->usage;
    }

    /** The kind of the key. */
    public function kind(): KeyKind
    {
        return $this->key instanceof PublicKey ? $this->key->kind() : KeyKind::Shared;
    }

    /**
     * The public key, of a key that has one: the key a JWK of public members is, and the public
     * half of a private one.
     */
    public function public(): ?PublicKey
    {
        return $this->key instanceof PublicKey ? $this->key : null;
    }

    /** The private key, of a JWK with private members. */
    public function private(): ?PrivateKey
    {
        return $this->private;
    }

    /** The shared key, of a JWK of type `oct`. */
    public function shared(): ?SharedKey
    {
        return $this->key instanceof SharedKey ? $this->key : null;
    }

    /** The key a signature is made with: the shared or the private key. */
    public function signing(): SharedKey|PrivateKey|null
    {
        return $this->key instanceof SharedKey ? $this->key : $this->private;
    }

    /** The key a signature is checked with: the shared or the public key. */
    public function verifying(): SharedKey|PublicKey
    {
        return $this->key;
    }

    /**
     * Whether the key may sign or verify under `algorithm`: it is of the kind the algorithm takes,
     * its `alg` names that algorithm or nothing, and its `use` is `sig` or nothing.
     *
     * Taking the algorithm from the token or the request alone would let its sender choose how it
     * is checked, so a verifier asks this of the key it found.
     */
    public function fits(Algorithm $algorithm): bool
    {
        return $algorithm->fits($this->kind())
            && ($this->algorithm === null || Algorithm::fromJws($this->algorithm) === $algorithm)
            && ($this->usage === null || $this->usage === 'sig');
    }

    /**
     * The JWK the text `json` holds, its keys named `name`.
     *
     * @throws KeyError
     */
    private static function text(#[SensitiveParameter] string $json, ?string $name): self
    {
        try {
            if (\strlen($json) > PublicKey::MOST_TEXT_BYTES) {
                throw new KeyError(Reason::TooLarge);
            }
            $object = json_decode($json, false, self::DEPTH);

            return $object instanceof stdClass
                ? self::object((array) $object, $name)
                : throw new KeyError(Reason::Json);
        } catch (KeyError $error) {
            throw $error->named($name);
        }
    }

    /**
     * The JWK the members `object` are, its keys named `name`.
     *
     * @internal {@see JwkSet} reads each member of a set with it.
     *
     * @param array<mixed> $object
     *
     * @throws KeyError
     */
    public static function object(#[SensitiveParameter] array $object, ?string $name): self
    {
        $id = self::member($object, 'kid');
        $algorithm = self::member($object, 'alg');
        $usage = self::member($object, 'use');
        $type = self::member($object, 'kty') ?? throw new KeyError(Reason::Json);
        [$key, $private] = match ($type) {
            'RSA' => self::rsa($object, $name),
            'EC' => self::ec($object, $name),
            'OKP' => self::okp($object, $name),
            'oct' => [SharedKey::of(self::secret(self::required($object, 'k'), $name)), null],
            default => throw new KeyError(Reason::Unsupported),
        };

        return new self($id, $algorithm, $usage, $key, $private);
    }

    /**
     * The key of type `RSA` `object` holds: public where it has no `d`, and private where it has
     * `d` and the five numbers that come with it.
     *
     * @param array<mixed> $object
     *
     * @return array{PublicKey, ?PrivateKey}
     *
     * @throws KeyError
     */
    private static function rsa(#[SensitiveParameter] array $object, ?string $name): array
    {
        $modulus = self::required($object, 'n');
        $exponent = self::required($object, 'e');
        $public = PublicKey::rsa($modulus, $exponent);
        $private = self::bytes($object, 'd');
        if ($private === null) {
            return [$public, null];
        }
        // A key of more than two primes is refused before its members are read.
        if (\array_key_exists('oth', $object)) {
            throw new KeyError(Reason::Unsupported);
        }
        $numbers = [];
        foreach (['p', 'q', 'dp', 'dq', 'qi'] as $member) {
            $numbers[] = self::bytes($object, $member);
        }
        // RFC 7518 lets a key be written with `d` alone. It is read with the primes, as every
        // library signs with them, so one without is refused.
        $given = array_filter($numbers, \is_string(...));
        if (\count($given) !== \count($numbers)) {
            throw new KeyError(Reason::Unsupported);
        }

        return [$public, PrivateKey::rsaNumbers([$modulus, $exponent, $private, ...$given], $name)];
    }

    /**
     * The key of type `EC` `object` holds, on the curve its `crv` names.
     *
     * @param array<mixed> $object
     *
     * @return array{PublicKey, ?PrivateKey}
     *
     * @throws KeyError
     */
    private static function ec(#[SensitiveParameter] array $object, ?string $name): array
    {
        $curve = Curve::tryFrom(self::member($object, 'crv') ?? throw new KeyError(Reason::Json))
            ?? throw new KeyError(Reason::Unsupported);
        $x = self::required($object, 'x');
        $y = self::required($object, 'y');
        // RFC 7518 has each coordinate written at the full length of the curve, so a shorter one
        // is a mistake and not a smaller number. With `x` at that length, the point is as long
        // as a point on the curve only where `y` is too, and is refused below where it is not.
        if (\strlen($x) !== $curve->length()) {
            throw new KeyError(Reason::Invalid);
        }
        $point = "\x04{$x}{$y}";
        $public = PublicKey::ec($curve, $point);
        $private = self::bytes($object, 'd');
        if ($private === null) {
            return [$public, null];
        }
        if (\strlen($private) !== $curve->length()) {
            throw new KeyError(Reason::Invalid);
        }

        return [$public, PrivateKey::ec($curve, $private, $point, $name)];
    }

    /**
     * The key of type `OKP` `object` holds, which is read on Ed25519 alone (RFC 8037): X25519
     * agrees on a key and signs nothing.
     *
     * @param array<mixed> $object
     *
     * @return array{PublicKey, ?PrivateKey}
     *
     * @throws KeyError
     */
    private static function okp(#[SensitiveParameter] array $object, ?string $name): array
    {
        if ((self::member($object, 'crv') ?? throw new KeyError(Reason::Json)) !== 'Ed25519') {
            throw new KeyError(Reason::Unsupported);
        }
        $public = PublicKey::ed25519(self::required($object, 'x'));
        $seed = self::bytes($object, 'd');
        if ($seed === null) {
            return [$public, null];
        }
        if (\strlen($seed) !== PrivateKey::ED25519_SEED_LENGTH) {
            throw new KeyError(Reason::Invalid);
        }

        return [$public, PrivateKey::ed25519($seed, $name)];
    }

    /**
     * The text of the member `name`, where it is there. A member that is not text is refused.
     *
     * @param array<mixed> $object
     *
     * @throws KeyError
     */
    private static function member(#[SensitiveParameter] array $object, string $name): ?string
    {
        $value = $object[$name] ?? null;

        return $value === null && !\array_key_exists($name, $object) || \is_string($value)
            ? $value
            : throw new KeyError(Reason::Json);
    }

    /**
     * The bytes the base64url member `name` holds, where it is there. JWS writes base64url without
     * padding, and with nothing in the bits after the last byte, so any other spelling is refused.
     *
     * @param array<mixed> $object
     *
     * @throws KeyError
     */
    private static function bytes(#[SensitiveParameter] array $object, string $name): ?string
    {
        $text = self::member($object, $name);

        return $text === null ? null : Base64Url::decoded($text) ?? throw new KeyError(Reason::Encoding);
    }

    /**
     * The bytes of the member `name`, which the key's type requires.
     *
     * @param array<mixed> $object
     *
     * @throws KeyError
     */
    private static function required(#[SensitiveParameter] array $object, string $name): string
    {
        return self::bytes($object, $name) ?? throw new KeyError(Reason::Json);
    }

    /** `bytes` as a secret named `name`. */
    private static function secret(#[SensitiveParameter] string $bytes, ?string $name): Secret
    {
        return $name === null ? Secret::of($bytes) : Secret::named($name, $bytes);
    }
}
