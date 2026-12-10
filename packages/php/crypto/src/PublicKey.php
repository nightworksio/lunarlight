<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use Lunarlight\Cbor\CborError;
use Lunarlight\Cbor\Document;
use Lunarlight\Cbor\Entries;
use Lunarlight\Cbor\Limits;
use Lunarlight\Cbor\Reason as CborReason;
use Lunarlight\Crypto\Internal\Pem;
use SensitiveParameter;

/**
 * A public key: what checks a signature, and what is published so that others can.
 *
 * It is read from a `SubjectPublicKeyInfo`, an RSA key's PKCS#1, either of those in PEM, a JWK
 * ({@see Jwk}) or a COSE key ({@see PublicKey::fromCose()}), and it is written back as each of them
 * but the last. Two keys are equal where they are the same key, however each was written. An
 * ML-DSA key has no JWK here, as JWS names no algorithm of it. Its numbers are the key's to
 * publish, so a dump shows its kind and its size and nothing more only because they say nothing to
 * a reader.
 */
final readonly class PublicKey
{
    /** The bytes of an Ed25519 public key. */
    public const int ED25519_LENGTH = 32;

    /** The bytes of an ML-DSA-44 public key (FIPS 204, section 4). */
    public const int ML_DSA_44_LENGTH = 1312;

    /** The bytes of an ML-DSA-65 public key. */
    public const int ML_DSA_65_LENGTH = 1952;

    /** The bytes of an ML-DSA-87 public key. */
    public const int ML_DSA_87_LENGTH = 2592;

    /** The content of the object identifier of each kind of ML-DSA key (RFC 9881). */
    private const array ML_DSA = [
        'ml_dsa_44' => Der::ML_DSA_44,
        'ml_dsa_65' => Der::ML_DSA_65,
        'ml_dsa_87' => Der::ML_DSA_87,
    ];

    /** How deep a COSE key is read: a map, and an array in it, its `key_ops`. */
    private const int COSE_DEPTH = 2;

    /** The most items a COSE key is read with: every label of an RSA private key, and room for more. */
    private const int COSE_ITEMS = 64;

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
     *                                        exponent; an EC key's point; an ML-DSA key's bytes
     */
    private function __construct(private KeyKind $kind, #[SensitiveParameter] private array $numbers) {}

    /**
     * The ML-DSA key of the kind `kind` that FIPS 204 encodes as `key`.
     *
     * @throws KeyError as `unsupported` where `kind` is not one of ML-DSA's, and as `invalid` where
     *                  `key` is not as long as a key of it
     */
    public static function mlDsa(KeyKind $kind, #[SensitiveParameter] string $key): self
    {
        $length = $kind->mlDsaLength() ?? throw new KeyError(Reason::Unsupported);

        return \strlen($key) === $length && $key !== '' ? new self($kind, [$key]) : throw new KeyError(Reason::Invalid);
    }

    /**
     * The key of the `COSE_Key` (RFC 9052, section 7) that `bytes` start with, in CTAP2's canonical
     * CBOR, with the algorithm its `alg` names and how many bytes it takes: what follows it, such as
     * an authenticator's extensions, is the caller's.
     *
     * The keys read are `EC2` on P-256 and P-384, `OKP` on Ed25519, `RSA` and `AKP` for ML-DSA, each
     * with an `alg` that fits it, required here: a signature is checked under the algorithm the key
     * names. Every coordinate is as long as its curve's, a point with one coordinate is
     * unsupported, and a key with a private part invalid; a label not read here is passed over. The
     * bytes are read within the CBOR reader's own limits, the key nested at most two deep and in at
     * most 64 items.
     *
     * @throws KeyError as `too_large` past those bounds; `encoding` where the bytes are not
     *                  canonical CBOR, or not a map with a `kty`, an `alg` and each member its type
     *                  needs, each of its type; `unsupported` for a type, a curve or an algorithm not
     *                  read here; and `invalid` where the algorithm does not fit the key or a value
     *                  is not as long as the key's are
     */
    public static function fromCose(#[SensitiveParameter] string $bytes): CoseKey
    {
        try {
            $document = Document::readPrefix($bytes, new Limits()->depth(self::COSE_DEPTH)->items(self::COSE_ITEMS));
        } catch (CborError $error) {
            $large = \in_array($error->reason(), [CborReason::TooLong, CborReason::Depth, CborReason::Items], true);

            throw new KeyError($large ? Reason::TooLarge : Reason::Encoding);
        }
        $members = $document->root()->map() ?? throw new KeyError(Reason::Encoding);
        $kty = self::coseNumber($members, 1);
        $algorithm = Algorithm::fromCose(self::coseNumber($members, 3)) ?? throw new KeyError(Reason::Unsupported);
        $key = match ($kty) {
            2 => self::coseEc2($members),
            1 => self::coseOkp($members),
            3 => self::coseRsa($members),
            7 => self::coseAkp($members, $algorithm),
            default => throw new KeyError(Reason::Unsupported),
        };
        if (!$algorithm->fits($key->kind)) {
            throw new KeyError(Reason::Invalid);
        }

        return new CoseKey($key, $algorithm, $document->length());
    }

    /**
     * The integer of the label `label`, which must be there. One that is text names something not
     * registered, which is not read here, and so is one past what an integer holds.
     */
    private static function coseNumber(Entries $members, int $label): int
    {
        $value = $members->integer($label) ?? throw new KeyError(Reason::Encoding);
        $integer = $value->integer();
        if ($integer === null) {
            throw new KeyError($value->text() === null ? Reason::Encoding : Reason::Unsupported);
        }

        return $integer->toInt() ?? throw new KeyError(Reason::Unsupported);
    }

    /** The bytes of the label `label`, which must be there. */
    private static function coseBytes(Entries $members, int $label): string
    {
        return $members->integer($label)?->bytes() ?? throw new KeyError(Reason::Encoding);
    }

    /** Refused as `invalid` where the key carries its private value under `label`. */
    private static function publicAlone(Entries $members, int $label): void
    {
        if ($members->integer($label) !== null) {
            throw new KeyError(Reason::Invalid);
        }
    }

    /** An `EC2` key: a point on P-256 or P-384 with both its coordinates. */
    private static function coseEc2(Entries $members): self
    {
        $curve = match (self::coseNumber($members, -1)) {
            1 => Curve::P256,
            2 => Curve::P384,
            default => throw new KeyError(Reason::Unsupported),
        };
        self::publicAlone($members, -4);
        $x = self::coseBytes($members, -2);
        $y = $members->integer(-3) ?? throw new KeyError(Reason::Encoding);
        // `y` as a boolean is its sign alone: the point is compressed.
        if ($y->boolean() !== null) {
            throw new KeyError(Reason::Unsupported);
        }
        $yBytes = $y->bytes() ?? throw new KeyError(Reason::Encoding);
        if (\strlen($x) !== $curve->length() || \strlen($yBytes) !== $curve->length()) {
            throw new KeyError(Reason::Invalid);
        }

        return self::ec($curve, self::UNCOMPRESSED . $x . $yBytes);
    }

    /** An `OKP` key: Ed25519's 32 bytes. */
    private static function coseOkp(Entries $members): self
    {
        if (self::coseNumber($members, -1) !== 6) {
            throw new KeyError(Reason::Unsupported);
        }
        self::publicAlone($members, -4);

        return self::ed25519(self::coseBytes($members, -2));
    }

    /** An `RSA` key: its modulus and public exponent, and no private part. */
    private static function coseRsa(Entries $members): self
    {
        foreach (range(-3, -12) as $label) {
            self::publicAlone($members, $label);
        }

        return self::rsa(self::coseBytes($members, -1), self::coseBytes($members, -2));
    }

    /** An `AKP` key of ML-DSA: its public value, of the parameter set the algorithm names. */
    private static function coseAkp(Entries $members, Algorithm $algorithm): self
    {
        self::publicAlone($members, -2);
        $key = self::coseBytes($members, -1);
        $kind = $algorithm->key();
        if ($kind->mlDsaLength() === null) {
            throw new KeyError(Reason::Invalid);
        }

        return self::mlDsa($kind, $key);
    }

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
        $kind = array_search($oid, self::ML_DSA, true);
        if ($kind === false) {
            throw new KeyError(Reason::Unsupported);
        }
        // RFC 9881 writes no parameters.
        if (!$algorithm->empty()) {
            throw $encoding;
        }

        return self::mlDsa(KeyKind::from($kind), $key);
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
            // The size OpenSSL gives an ML-DSA key: its bytes, as bits.
            KeyKind::MlDsa44, KeyKind::MlDsa65, KeyKind::MlDsa87 => 8 * \strlen($this->numbers[0]),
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
     * zeros; an elliptic curve key's point, `0x04` and then `x` and `y` at the full length of
     * the curve; or an ML-DSA key as FIPS 204 encodes it, of the parameter set its kind names.
     *
     * @return array{kind: 'ed25519', key: non-empty-string}|array{
     *     kind: 'rsa',
     *     modulus: non-empty-string,
     *     exponent: non-empty-string,
     * }|array{kind: 'ec', curve: Curve, point: non-empty-string}|array{
     *     kind: 'ml_dsa',
     *     parameters: KeyKind,
     *     key: non-empty-string,
     * }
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
            $this->kind->mlDsaLength() !== null => [
                'kind' => 'ml_dsa',
                'parameters' => $this->kind,
                'key' => $this->numbers[0],
            ],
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
            $this->kind->mlDsaLength() !== null => [
                Der::oid(self::ML_DSA[$this->kind->value] ?? ''),
                $this->numbers[0],
            ],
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
     * or `use` is the caller's to add. An ML-DSA key has none, which JWS gives no form.
     */
    public function toJwk(): ?string
    {
        if ($this->kind->mlDsaLength() !== null) {
            return null;
        }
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
