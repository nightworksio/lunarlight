<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use JsonSerializable;
use Lunarlight\Bytes\Lists;
use Lunarlight\Crypto\Internal\Der;
use Lunarlight\Crypto\Internal\Pem;
use Lunarlight\Secret\HoldsSecret;
use Lunarlight\Secret\Secret;
use SensitiveParameter;
use Stringable;

/**
 * A private key, which signs.
 *
 * It is held as PKCS#8 DER (RFC 5958), the one form every library reads a key of each kind from,
 * in a {@see Secret}: printing it, dumping it and encoding it as JSON show its kind and the
 * secret's name and never its bytes, and it cannot be serialised. An RSA key written as PKCS#1, an
 * EC key written as SEC1, and a key read from a JWK, are written into PKCS#8 as they are read, so
 * whatever signs with it reads one form. A key that cannot be read is refused when it is made, so
 * one that is held can be signed with.
 */
final readonly class PrivateKey implements JsonSerializable, Stringable
{
    use HoldsSecret;

    /** The bytes of an Ed25519 private key, its seed. */
    public const int ED25519_SEED_LENGTH = 32;

    /** The DER of a PKCS#8 version 0, which is every key's but one that carries its public key beside it. */
    private const string VERSION_0 = "\x02\x01\x00";

    /** The DER of version 1 of an EC private key, the only one there is. */
    private const string EC_VERSION = "\x02\x01\x01";

    private function __construct(private KeyKind $kind, Secret $der)
    {
        $this->secret = $der;
    }

    /**
     * The key the one PEM block in `text` holds: a `PRIVATE KEY`, which is PKCS#8, an
     * `RSA PRIVATE KEY`, which is PKCS#1, or an `EC PRIVATE KEY`, which is SEC1. It is named after
     * the secret.
     *
     * An encrypted key is refused: its block has headers, or is an `ENCRYPTED PRIVATE KEY`, and
     * the password is the caller's to apply.
     *
     * @throws KeyError where `text` is not one such block, or what it holds cannot be read as
     *                  {@see PrivateKey::fromPkcs8()}, {@see PrivateKey::fromPkcs1()} and
     *                  {@see PrivateKey::fromSec1()} read it
     */
    public static function fromPem(Secret $text): self
    {
        $name = $text->name;
        try {
            if (\strlen($text->expose()) > PublicKey::MOST_TEXT_BYTES) {
                throw new KeyError(Reason::TooLarge);
            }
            [$label, $der] = Pem::unarmour($text->expose()) ?? ['', ''];

            return match ($label) {
                Pem::PRIVATE_KEY => self::pkcs8($der, $name),
                Pem::RSA_PRIVATE_KEY => self::pkcs1($der, $name),
                Pem::EC_PRIVATE_KEY => self::sec1($der, $name),
                default => throw new KeyError(Reason::Armour),
            };
        } catch (KeyError $error) {
            throw $error->named($name);
        }
    }

    /**
     * The key a DER PKCS#8 `PrivateKeyInfo` or `OneAsymmetricKey` holds (RFC 5958): an RSA key, an
     * EC key on P-256 or P-384, or an Ed25519 key (RFC 8410).
     *
     * @throws KeyError where `der` is not one, or holds a key of another algorithm or curve
     */
    public static function fromPkcs8(Secret $der): self
    {
        try {
            return new self(self::kindOf($der->expose()), $der);
        } catch (KeyError $error) {
            throw $error->named($der->name);
        }
    }

    /**
     * The RSA key a DER PKCS#1 `RSAPrivateKey` holds (RFC 8017, appendix A.1.2), which is how
     * some services hand out a key they made.
     *
     * @throws KeyError where `der` is not one with two primes
     */
    public static function fromPkcs1(Secret $der): self
    {
        try {
            return self::pkcs1($der->expose(), $der->name);
        } catch (KeyError $error) {
            throw $error->named($der->name);
        }
    }

    /**
     * The elliptic curve key a DER SEC1 `ECPrivateKey` holds (RFC 5915), on P-256 or P-384, which
     * is how OpenSSL writes a key it makes with `ecparam`.
     *
     * The structure has to name its curve: outside PKCS#8 nothing else says which one the key is
     * on, and RFC 5915 has every writer name it.
     *
     * @throws KeyError where `der` is not one, names no curve, or names another than these
     */
    public static function fromSec1(Secret $der): self
    {
        try {
            return self::sec1($der->expose(), $der->name);
        } catch (KeyError $error) {
            throw $error->named($der->name);
        }
    }

    /**
     * @internal The RSA key of the big-endian numbers of a PKCS#1 key, in its order: the modulus,
     * the public and private exponents, the two primes, the exponents modulo each prime less one,
     * and the inverse of the second prime modulo the first.
     *
     * @param list<string> $numbers
     *
     * @throws KeyError
     */
    public static function rsaNumbers(#[SensitiveParameter] array $numbers, ?string $name): self
    {
        $integers = implode('', Lists::map(Der::integer(...), $numbers));

        return self::pkcs1(Der::write(Der::SEQUENCE, self::VERSION_0 . $integers), $name);
    }

    /**
     * @internal The key on `curve` whose private value is `private` and whose public point is
     * `point`, written as RFC 5915 writes it, in PKCS#8.
     *
     * @throws KeyError
     */
    public static function ec(
        Curve $curve,
        #[SensitiveParameter]
        string $private,
        #[SensitiveParameter]
        string $point,
        ?string $name,
    ): self {
        $key = Der::write(
            Der::SEQUENCE,
            self::EC_VERSION
            . Der::write(Der::OCTET_STRING, $private)
            . Der::write(Der::CONTEXT_1, Der::write(Der::BIT_STRING, "\0" . $point)),
        );

        return self::pkcs8(self::wrap(self::ecAlgorithm($curve), $key), $name);
    }

    /**
     * @internal The Ed25519 key whose seed is `seed`, written as RFC 8410 writes it.
     *
     * @throws KeyError
     */
    public static function ed25519(#[SensitiveParameter] string $seed, ?string $name): self
    {
        $algorithm = Der::write(Der::SEQUENCE, Der::oid(Der::ED25519));

        return self::pkcs8(self::wrap($algorithm, Der::write(Der::OCTET_STRING, $seed)), $name);
    }

    /** The kind of the key. */
    public function kind(): KeyKind
    {
        return $this->kind;
    }

    /**
     * The key as PKCS#8 DER, for the implementation that signs with it. A secret's bytes leave a
     * key only through a method whose name starts with `expose`, so that every place they do is
     * found by its name; the DER is still a {@see Secret}.
     */
    public function exposePkcs8(): Secret
    {
        return $this->secret;
    }

    /**
     * The 32 bytes of seed an Ed25519 key is, for the implementation that signs with it, and
     * nothing where it is a key of another kind. It is a secret named as the key is, and leaves
     * the key through a method whose name starts with `expose`, as the DER does.
     */
    public function exposeEd25519Seed(): ?Secret
    {
        if ($this->kind !== KeyKind::Ed25519) {
            return null;
        }
        // The kind was read from this structure, so each part of it is where it was then: the
        // seed is the 32 bytes of an `OCTET STRING`, after its tag and its length.
        $info = new Der(Der::whole($this->secret->expose(), Der::SEQUENCE) ?? '');
        $info->version();
        $info->element(Der::SEQUENCE);

        $seed = substr($info->element(Der::OCTET_STRING) ?? '', 2);

        return $this->secret->name === null ? Secret::of($seed) : Secret::named($this->secret->name, $seed);
    }

    /**
     * @internal The public point an EC key carries beside its private value, as RFC 5915 tags it
     * `[1]`, and nothing where it carries none or is a key of another kind. It was read as a point
     * on the key's curve when the key was, so it is one.
     */
    public function ecPoint(): ?string
    {
        return $this->kind->curve() === null ? null : $this->point();
    }

    /** The public point the structure of an EC key carries, or nothing. */
    private function point(): ?string
    {
        // The kind was read from this structure, so each part of it is where it was then.
        $info = new Der(Der::whole($this->secret->expose(), Der::SEQUENCE) ?? '');
        $info->version();
        $info->element(Der::SEQUENCE);
        $key = new Der(Der::whole($info->element(Der::OCTET_STRING) ?? '', Der::SEQUENCE) ?? '');
        $key->version();
        $key->element(Der::OCTET_STRING);
        $key->optional(Der::CONTEXT_0);
        $public = $key->optional(Der::CONTEXT_1);

        return $public === null ? null : Der::bits(Der::whole($public, Der::BIT_STRING));
    }

    /** The key as a `PRIVATE KEY` PEM block, a secret named as the key is. */
    public function toPem(): Secret
    {
        $block = Pem::armour($this->secret->expose(), Pem::PRIVATE_KEY);

        return $this->secret->name === null ? Secret::of($block) : Secret::named($this->secret->name, $block);
    }

    /**
     * The kind of the key and the secret's name, never its bytes.
     *
     * @return array{kind: string, der: string}
     */
    public function __debugInfo(): array
    {
        return ['kind' => $this->kind->name(), 'der' => $this->secret->redacted()];
    }

    /**
     * The key PKCS#8 `der` holds, named `name`.
     *
     * @throws KeyError
     */
    private static function pkcs8(#[SensitiveParameter] string $der, ?string $name): self
    {
        $kind = self::kindOf($der);

        return new self($kind, $name === null ? Secret::of($der) : Secret::named($name, $der));
    }

    /**
     * The RSA key PKCS#1 `der` holds, named `name`, written into PKCS#8.
     *
     * @throws KeyError
     */
    private static function pkcs1(#[SensitiveParameter] string $der, ?string $name): self
    {
        self::rsa($der);
        $algorithm = Der::write(Der::SEQUENCE, Der::oid(Der::RSA_ENCRYPTION) . Der::write(Der::NULL, ''));

        return self::pkcs8(self::wrap($algorithm, $der), $name);
    }

    /**
     * The key SEC1 `der` holds, named `name`, written into PKCS#8 on the curve it names. The
     * structure goes in as it is, its curve still named inside, and is read through there as any
     * PKCS#8 key is.
     *
     * @throws KeyError
     */
    private static function sec1(#[SensitiveParameter] string $der, ?string $name): self
    {
        return self::pkcs8(self::wrap(self::ecAlgorithm(self::namedCurve($der)), $der), $name);
    }

    /** The `AlgorithmIdentifier` of a key on `curve`. */
    private static function ecAlgorithm(Curve $curve): string
    {
        return Der::write(Der::SEQUENCE, Der::oid(Der::EC_PUBLIC_KEY) . Der::oid($curve->oid()));
    }

    /** The PKCS#8 key of `algorithm` whose own structure is `key`. */
    private static function wrap(string $algorithm, #[SensitiveParameter] string $key): string
    {
        return Der::write(Der::SEQUENCE, self::VERSION_0 . $algorithm . Der::write(Der::OCTET_STRING, $key));
    }

    /**
     * The kind of the key the PKCS#8 `der` holds, once its structure, and that of the key inside
     * it, are read through.
     *
     * @throws KeyError
     */
    private static function kindOf(#[SensitiveParameter] string $der): KeyKind
    {
        if (\strlen($der) > PublicKey::MOST_KEY_BYTES) {
            throw new KeyError(Reason::TooLarge);
        }
        $encoding = new KeyError(Reason::Encoding);
        $info = new Der(Der::whole($der, Der::SEQUENCE) ?? throw $encoding);
        $version = $info->version();
        $algorithm = new Der($info->element(Der::SEQUENCE) ?? throw $encoding);
        $key = $info->element(Der::OCTET_STRING) ?? throw $encoding;
        // The attributes say nothing a signature needs, and are passed over.
        $info->optional(Der::CONTEXT_0);
        // Version 1 may carry the public key, which RFC 5958 tags `[1]` in place of a `BIT STRING`,
        // and some writers wrap in `[1]` instead. The implementation that signs is the one to
        // check it against the private key, so here it is passed over too.
        if ($version === 1) {
            // @infection-ignore-all equivalent: either order passes over the one of the two that is there
            $info->optional(Der::CONTEXT_1) ?? $info->optional(Der::IMPLICIT_1);
        } elseif ($version !== 0) {
            throw $encoding;
        }
        if (!$info->empty()) {
            throw $encoding;
        }
        $oid = $algorithm->element(Der::OID) ?? throw $encoding;
        if ($oid === Der::RSA_ENCRYPTION) {
            $parameters = $algorithm->optional(Der::NULL);
            if (!$algorithm->empty() || ($parameters !== null && $parameters !== '')) {
                throw $encoding;
            }
            self::rsa($key);

            return KeyKind::Rsa;
        }
        if ($oid === Der::EC_PUBLIC_KEY) {
            $curve = Curve::ofOid($algorithm->element(Der::OID) ?? throw $encoding);
            if (!$algorithm->empty()) {
                throw $encoding;
            }
            self::ecKey($key, $curve);

            return KeyKind::ec($curve);
        }
        if ($oid === Der::ED25519) {
            if (!$algorithm->empty()) {
                throw $encoding;
            }
            $seed = Der::whole($key, Der::OCTET_STRING) ?? throw $encoding;
            if (\strlen($seed) !== self::ED25519_SEED_LENGTH) {
                throw new KeyError(Reason::Invalid);
            }

            return KeyKind::Ed25519;
        }

        throw new KeyError(Reason::Unsupported);
    }

    /**
     * Reads PKCS#1 `der` through: a version 0 key of two primes and its eight numbers. A key of
     * more primes, version 1, is refused as one that is not read here.
     *
     * @throws KeyError
     */
    private static function rsa(#[SensitiveParameter] string $der): void
    {
        if (\strlen($der) > PublicKey::MOST_KEY_BYTES) {
            throw new KeyError(Reason::TooLarge);
        }
        $encoding = new KeyError(Reason::Encoding);
        $numbers = new Der(Der::whole($der, Der::SEQUENCE) ?? throw $encoding);
        $version = $numbers->version();
        if ($version === 1) {
            throw new KeyError(Reason::Unsupported);
        }
        if ($version !== 0) {
            throw $encoding;
        }
        $modulus = $numbers->unsigned() ?? throw $encoding;
        $exponent = $numbers->unsigned() ?? throw $encoding;
        for ($number = 0; $number < 6; ++$number) {
            $numbers->unsigned() ?? throw $encoding;
        }
        if (!$numbers->empty()) {
            throw $encoding;
        }
        // A modulus longer than an RSA key is read at is refused there as too large.
        PublicKey::rsa($modulus, $exponent);
    }

    /**
     * The curve the RFC 5915 `ECPrivateKey` `der` names in its parameters, which follow its
     * version and its private value. One that names none cannot be placed on a curve, and is
     * refused as not written the way the RFC has it written.
     *
     * @throws KeyError
     */
    private static function namedCurve(#[SensitiveParameter] string $der): Curve
    {
        $encoding = new KeyError(Reason::Encoding);
        $key = new Der(Der::whole($der, Der::SEQUENCE) ?? throw $encoding);
        $key->version() ?? throw $encoding;
        $key->element(Der::OCTET_STRING) ?? throw $encoding;
        $named = $key->optional(Der::CONTEXT_0) ?? throw $encoding;

        return Curve::ofOid(Der::whole($named, Der::OID) ?? throw $encoding);
    }

    /**
     * Reads the RFC 5915 `ECPrivateKey` `der` on `curve` through: version 1, a private value at
     * the curve's length, the curve again where it is named, and the public point where it is
     * given.
     *
     * @throws KeyError
     */
    private static function ecKey(#[SensitiveParameter] string $der, Curve $curve): void
    {
        $encoding = new KeyError(Reason::Encoding);
        $key = new Der(Der::whole($der, Der::SEQUENCE) ?? throw $encoding);
        if ($key->version() !== 1) {
            throw $encoding;
        }
        $private = $key->element(Der::OCTET_STRING) ?? throw $encoding;
        $named = $key->optional(Der::CONTEXT_0);
        if ($named !== null && Curve::ofOid(Der::whole($named, Der::OID) ?? throw $encoding) !== $curve) {
            throw new KeyError(Reason::Invalid);
        }
        $public = $key->optional(Der::CONTEXT_1);
        if ($public !== null) {
            PublicKey::ec($curve, Der::bits(Der::whole($public, Der::BIT_STRING)) ?? throw $encoding);
        }
        if (!$key->empty()) {
            throw $encoding;
        }
        if (\strlen($private) !== $curve->length()) {
            throw new KeyError(Reason::Invalid);
        }
    }
}
