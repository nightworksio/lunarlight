<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use Lunarlight\Crypto\Internal\Der;
use Lunarlight\Crypto\Internal\Pem;
use SensitiveParameter;

/**
 * A public key: what checks a signature, and what is published so that others can.
 *
 * It is read from a `SubjectPublicKeyInfo`, an RSA key's PKCS#1, either of those in PEM, or a JWK
 * ({@see Jwk}), and it is written back as each of them. Two keys are equal where they are the same
 * key, however each was written. Its numbers are the key's to publish, so a dump shows its kind
 * and its size and nothing more only because they say nothing to a reader.
 */
final readonly class PublicKey
{
    /** The bytes of an Ed25519 public key. */
    public const int ED25519_LENGTH = 32;

    /**
     * The most bytes an RSA modulus is read with: 16384 bits, twice what any library signs with.
     * A longer one is refused before any arithmetic is asked of it.
     */
    public const int MOST_RSA_BYTES = 2048;

    /**
     * The fewest bits of an RSA modulus a signature is made or checked with: RFC 7518 asks for 2048
     * at least, in section 3.3.
     */
    public const int FEWEST_RSA_BITS = 2048;

    /**
     * The most bits of an RSA modulus a signature is made or checked with. Every bit more is work
     * for whoever checks a signature, and no library signs with more.
     */
    public const int MOST_RSA_BITS = 8192;

    /** The largest public exponent of an RSA key a signature is checked with: 2^33 - 1, as the libraries take it. */
    private const int LARGEST_EXPONENT = (1 << 33) - 1;

    /** The most bytes of DER a key is read from. An RSA private key of the longest modulus fits several times over. */
    public const int MOST_KEY_BYTES = 32 * 1024;

    /**
     * The most bytes of text a key is read from: a PEM block or a JWK. Twice
     * {@see PublicKey::MOST_KEY_BYTES}, because base64 takes a third more room than the bytes it
     * holds, and its lines more, so that every key that is read as DER is read again from the PEM
     * it is written as.
     */
    public const int MOST_TEXT_BYTES = 2 * self::MOST_KEY_BYTES;

    /**
     * The first byte of a point written with both of its coordinates, which is how a JWK and every
     * library write one.
     */
    private const string UNCOMPRESSED = "\x04";

    /**
     * @param list<non-empty-string> $numbers an Ed25519 key's bytes; an RSA key's modulus and
     *                                        exponent; an EC key's point
     */
    private function __construct(private KeyKind $kind, #[SensitiveParameter] private array $numbers) {}

    /**
     * The Ed25519 key whose 32 bytes are `key`.
     *
     * @throws KeyError as `invalid` where it is not 32 bytes long
     */
    public static function ed25519(#[SensitiveParameter] string $key): self
    {
        return \strlen($key) === self::ED25519_LENGTH
            ? new self(KeyKind::Ed25519, [$key])
            : throw new KeyError(Reason::Invalid);
    }

    /**
     * The RSA key of the big-endian `modulus` and public `exponent`.
     *
     * Leading zero bytes add nothing to either and are taken off, so a key padded with zeros is
     * the same key and no longer than it is.
     *
     * @throws KeyError as `too_large` where the modulus is longer than
     *                  {@see PublicKey::MOST_RSA_BYTES}, and as `invalid` where either is zero or
     *                  the exponent is longer than the modulus
     */
    public static function rsa(#[SensitiveParameter] string $modulus, #[SensitiveParameter] string $exponent): self
    {
        $modulus = ltrim($modulus, "\0");
        $exponent = ltrim($exponent, "\0");
        if (\strlen($modulus) > self::MOST_RSA_BYTES) {
            throw new KeyError(Reason::TooLarge);
        }
        if ($modulus === '' || $exponent === '' || \strlen($exponent) > \strlen($modulus)) {
            throw new KeyError(Reason::Invalid);
        }

        return new self(KeyKind::Rsa, [$modulus, $exponent]);
    }

    /**
     * The key on `curve` whose point is `point`, with both of its coordinates. Whether the point
     * is on the curve is for the implementation that checks a signature with it to judge, as
     * every one of them does.
     *
     * @throws KeyError as `unsupported` where the point is written with one coordinate, which is
     *                  not read here, and as `invalid` where it is not as long as a point on the
     *                  curve
     */
    public static function ec(Curve $curve, #[SensitiveParameter] string $point): self
    {
        $length = $curve->length();
        if (str_starts_with($point, self::UNCOMPRESSED) && \strlen($point) === 1 + 2 * $length) {
            return new self(KeyKind::ec($curve), [$point]);
        }
        $compressed = $point !== '' && ($point[0] === "\x02" || $point[0] === "\x03")
            && \strlen($point) === 1 + $length;

        throw new KeyError($compressed ? Reason::Unsupported : Reason::Invalid);
    }

    /**
     * The key a DER `SubjectPublicKeyInfo` holds (RFC 5280, section 4.1.2.7): what
     * `openssl pkey -pubout` writes, and what an ActivityPub actor publishes.
     *
     * @throws KeyError where `der` is not one, or holds a key of another algorithm or curve
     */
    public static function fromSpki(#[SensitiveParameter] string $der): self
    {
        if (\strlen($der) > self::MOST_KEY_BYTES) {
            throw new KeyError(Reason::TooLarge);
        }
        $encoding = new KeyError(Reason::Encoding);
        $info = new Der(Der::whole($der, Der::SEQUENCE) ?? throw $encoding);
        $algorithm = new Der($info->element(Der::SEQUENCE) ?? throw $encoding);
        $key = Der::bits($info->element(Der::BIT_STRING)) ?? throw $encoding;
        if (!$info->empty()) {
            throw $encoding;
        }

        $oid = $algorithm->element(Der::OID) ?? throw $encoding;
        if ($oid === Der::RSA_ENCRYPTION) {
            // RFC 3279 writes the parameters as NULL; some writers leave them out, and either is
            // the same key.
            $parameters = $algorithm->optional(Der::NULL);
            if (!$algorithm->empty() || ($parameters !== null && $parameters !== '')) {
                throw $encoding;
            }

            return self::fromPkcs1($key);
        }
        if ($oid === Der::EC_PUBLIC_KEY) {
            $curve = $algorithm->element(Der::OID) ?? throw $encoding;
            if (!$algorithm->empty()) {
                throw $encoding;
            }

            return self::ec(Curve::ofOid($curve), $key);
        }
        if ($oid === Der::ED25519) {
            if (!$algorithm->empty()) {
                throw $encoding;
            }

            return self::ed25519($key);
        }

        throw new KeyError(Reason::Unsupported);
    }

    /**
     * The RSA key a DER PKCS#1 `RSAPublicKey` holds (RFC 8017, appendix A.1.1).
     *
     * @throws KeyError where `der` is not one, or its numbers cannot be a key's
     */
    public static function fromPkcs1(#[SensitiveParameter] string $der): self
    {
        if (\strlen($der) > self::MOST_KEY_BYTES) {
            throw new KeyError(Reason::TooLarge);
        }
        $encoding = new KeyError(Reason::Encoding);
        $numbers = new Der(Der::whole($der, Der::SEQUENCE) ?? throw $encoding);
        $modulus = $numbers->unsigned() ?? throw $encoding;
        $exponent = $numbers->unsigned() ?? throw $encoding;
        if (!$numbers->empty()) {
            throw $encoding;
        }

        return self::rsa($modulus, $exponent);
    }

    /**
     * The key the one PEM block `text` holds: a `PUBLIC KEY`, which is a `SubjectPublicKeyInfo`,
     * or an `RSA PUBLIC KEY`, which is PKCS#1.
     *
     * @throws KeyError where `text` is not one such block, or what it holds cannot be read as
     *                  {@see PublicKey::fromSpki()} and {@see PublicKey::fromPkcs1()} read it
     */
    public static function fromPem(#[SensitiveParameter] string $text): self
    {
        if (\strlen($text) > self::MOST_TEXT_BYTES) {
            throw new KeyError(Reason::TooLarge);
        }
        [$label, $der] = Pem::unarmour($text) ?? ['', ''];

        return match ($label) {
            Pem::PUBLIC_KEY => self::fromSpki($der),
            Pem::RSA_PUBLIC_KEY => self::fromPkcs1($der),
            default => throw new KeyError(Reason::Armour),
        };
    }

    /** The kind of the key. */
    public function kind(): KeyKind
    {
        return $this->kind;
    }

    /**
     * How many bits the key has: an RSA key's modulus, counted from its first bit that is set, or
     * the size of its curve.
     */
    public function bits(): int
    {
        return match ($this->kind) {
            KeyKind::Rsa => 8 * \strlen($this->numbers[0]) - 8 + \strlen(decbin(\ord($this->numbers[0][0]))),
            KeyKind::EcP384 => 384,
            default => 256,
        };
    }

    /**
     * Whether a signature is made or checked with the key at all: an RSA key is taken where its
     * modulus is odd and of {@see PublicKey::FEWEST_RSA_BITS} to {@see PublicKey::MOST_RSA_BITS}
     * bits, and its exponent odd, above 1 and at most 2^33 - 1. A key of another kind holds to no
     * bound here.
     *
     * A key that is read is not therefore one to check with: an even modulus is no RSA key, an
     * exponent of 1 makes everything its own signature, and a short key is forged. A caller tells
     * such a key from a signature that does not hold by asking this before there is one.
     */
    public function takes(): bool
    {
        return $this->takesFrom(self::FEWEST_RSA_BITS);
    }

    /**
     * Whether a signature is made or checked with the key, as {@see PublicKey::takes()} says, with
     * RSA keys of `fewestBits` bits and more: a rule about key sizes is the caller's, one that has
     * promised to take what another verifier takes.
     */
    public function takesFrom(int $fewestBits): bool
    {
        if ($this->kind !== KeyKind::Rsa) {
            return true;
        }
        $bits = $this->bits();
        // An exponent past the largest is read as a float, or as infinity, and is refused before
        // it is asked whether it is odd.
        $exponent = hexdec(bin2hex($this->numbers[1]));

        return $bits >= $fewestBits && $bits <= self::MOST_RSA_BITS && (\ord($this->numbers[0][-1]) & 1) === 1
            && $exponent > 1 && $exponent <= self::LARGEST_EXPONENT && $exponent % 2 === 1;
    }

    /**
     * The numbers the key is, for the implementation that checks signatures with it: an Ed25519
     * key's 32 bytes; an RSA key's modulus and public exponent, each big-endian without leading
     * zeros; or an elliptic curve key's point, `0x04` and then `x` and `y` at the full length of
     * the curve.
     *
     * @return array{kind: 'ed25519', key: non-empty-string}|array{
     *     kind: 'rsa',
     *     modulus: non-empty-string,
     *     exponent: non-empty-string,
     * }|array{kind: 'ec', curve: Curve, point: non-empty-string}
     */
    public function material(): array
    {
        $curve = $this->kind->curve();

        return match (true) {
            $this->kind === KeyKind::Rsa => [
                'kind' => 'rsa',
                'modulus' => $this->numbers[0],
                'exponent' => $this->numbers[1],
            ],
            $curve !== null => ['kind' => 'ec', 'curve' => $curve, 'point' => $this->numbers[0]],
            default => ['kind' => 'ed25519', 'key' => $this->numbers[0]],
        };
    }

    /** Whether `other` is the same key, however each was written. */
    public function equals(self $other): bool
    {
        return $this->kind === $other->kind && $this->numbers === $other->numbers;
    }

    /** The key as a DER `SubjectPublicKeyInfo`. */
    public function toSpki(): string
    {
        $curve = $this->kind->curve();
        [$algorithm, $key] = match (true) {
            $this->kind === KeyKind::Rsa => [
                Der::oid(Der::RSA_ENCRYPTION) . Der::write(Der::NULL, ''),
                $this->toPkcs1() ?? '',
            ],
            $curve !== null => [Der::oid(Der::EC_PUBLIC_KEY) . Der::oid($curve->oid()), $this->numbers[0]],
            default => [Der::oid(Der::ED25519), $this->numbers[0]],
        };

        return Der::write(
            Der::SEQUENCE,
            Der::write(Der::SEQUENCE, $algorithm) . Der::write(Der::BIT_STRING, "\0" . $key),
        );
    }

    /** An RSA key as a DER PKCS#1 `RSAPublicKey`, and nothing for a key of another kind, which has no such form. */
    public function toPkcs1(): ?string
    {
        return $this->kind === KeyKind::Rsa
            ? Der::write(Der::SEQUENCE, Der::integer($this->numbers[0]) . Der::integer($this->numbers[1]))
            : null;
    }

    /** The key as a `PUBLIC KEY` PEM block, its `SubjectPublicKeyInfo` in lines of 64 characters. */
    public function toPem(): string
    {
        return Pem::armour($this->toSpki(), Pem::PUBLIC_KEY);
    }

    /**
     * The key as a JWK with the members its type requires and no other, in the order of their
     * names and with no white space.
     *
     * That is the text RFC 7638 hashes for the key's thumbprint, so the SHA-256 of this text, in
     * base64url, is the key's JWK thumbprint, the same however the key was written. A `kid`, `alg`
     * or `use` is the caller's to add.
     */
    public function toJwk(): string
    {
        $first = Base64Url::encoded($this->numbers[0]);
        $curve = $this->kind->curve();
        if ($this->kind === KeyKind::Rsa) {
            $exponent = Base64Url::encoded($this->numbers[1]);

            return "{\"e\":\"{$exponent}\",\"kty\":\"RSA\",\"n\":\"{$first}\"}";
        }
        if ($curve !== null) {
            $length = $curve->length();
            $x = Base64Url::encoded(substr($this->numbers[0], 1, $length));
            $y = Base64Url::encoded(substr($this->numbers[0], 1 + $length));

            return "{\"crv\":\"{$curve->jwk()}\",\"kty\":\"EC\",\"x\":\"{$x}\",\"y\":\"{$y}\"}";
        }

        return "{\"crv\":\"Ed25519\",\"kty\":\"OKP\",\"x\":\"{$first}\"}";
    }

    /**
     * The kind of the key and its size, which is what tells two keys apart in a log.
     *
     * @return array{kind: string, bits: int}
     */
    public function __debugInfo(): array
    {
        return ['kind' => $this->kind->name(), 'bits' => $this->bits()];
    }
}
