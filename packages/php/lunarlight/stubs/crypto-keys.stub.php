<?php

// The classes ext-lunarlight registers for `crypto`, under `Lunarlight\Crypto\`, as PHP declares
// them, for an analysis and for an editor: its signature algorithms, the keys they take and the
// drawing of keys. The stubs of `crypto` are a file for each part of it,
// `crypto-<part>.stub.php`. A plain value is a `readonly` property, which the extension serves
// by a getter. It is never loaded: the extension defines these classes. The extension's
// `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Crypto {
    use Lunarlight\Problem\Refusal;
    use Lunarlight\Secret\Secret;
    use Random\Randomizer;
    use RuntimeException;
    use SensitiveParameter;
    use TypeError;

    /**
     * A signature algorithm, by the name the crate gives it, found again by the name JWS or HTTP
     * Message Signatures give it, or the number COSE gives it. Two are checked and never made, as
     * {@see Algorithm::signs()} says: RSA over SHA-1, which a TPM still attests with, and ML-DSA.
     */
    enum Algorithm: string
    {
        case HmacSha256 = 'HmacSha256';
        case HmacSha384 = 'HmacSha384';
        case HmacSha512 = 'HmacSha512';
        case RsaPkcs1Sha256 = 'RsaPkcs1Sha256';
        case RsaPkcs1Sha384 = 'RsaPkcs1Sha384';
        case RsaPkcs1Sha512 = 'RsaPkcs1Sha512';

        /** RSASSA-PKCS1-v1_5 over SHA-1, checked and never made. */
        case RsaPkcs1Sha1 = 'RsaPkcs1Sha1';
        case RsaPssSha256 = 'RsaPssSha256';
        case RsaPssSha384 = 'RsaPssSha384';
        case RsaPssSha512 = 'RsaPssSha512';
        case EcdsaP256Sha256 = 'EcdsaP256Sha256';

        /** ECDSA on P-256 over SHA-384, as a certificate may be signed. */
        case EcdsaP256Sha384 = 'EcdsaP256Sha384';

        /** ECDSA on P-384 over SHA-256, as a certificate may be signed. */
        case EcdsaP384Sha256 = 'EcdsaP384Sha256';
        case EcdsaP384Sha384 = 'EcdsaP384Sha384';
        case Ed25519 = 'Ed25519';

        /** ML-DSA-44 (FIPS 204), checked and never made. */
        case MlDsa44 = 'MlDsa44';

        /** ML-DSA-65, checked and never made. */
        case MlDsa65 = 'MlDsa65';

        /** ML-DSA-87, checked and never made. */
        case MlDsa87 = 'MlDsa87';

        /** The algorithm JWS names `name`, as it is written; `Ed25519` is read as well as `EdDSA`. */
        public static function fromJws(string $name): ?self
        {
        }

        /** The algorithm HTTP Message Signatures name `name`. */
        public static function fromHttp(string $name): ?self
        {
        }

        /** The algorithm COSE numbers `number`, those RFC 9864 gives by curve among them. */
        public static function fromCose(int $number): ?self
        {
        }

        /** The kind of key it signs and checks with. */
        public function key(): KeyKind
        {
        }

        /** Whether a signature is made under it here, and not only checked. */
        public function signs(): bool
        {
        }

        /** The name JWS gives it, or null where it gives none. */
        public function jws(): ?string
        {
        }

        /** The name HTTP Message Signatures give it, or null where their registry has none. */
        public function http(): ?string
        {
        }

        /** The number COSE gives it, ECDSA's by its hash, or null where it gives none. */
        public function cose(): ?int
        {
        }

        /** Whether a key of `kind` is one it takes. */
        public function fits(KeyKind $kind): bool
        {
        }
    }

    /** The kind of key a signature is made or checked with, by its name in every language. */
    enum KeyKind: string
    {
        case Shared = 'shared';
        case Rsa = 'rsa';
        case EcP256 = 'ec_p256';
        case EcP384 = 'ec_p384';
        case Ed25519 = 'ed25519';
        case MlDsa44 = 'ml_dsa_44';
        case MlDsa65 = 'ml_dsa_65';
        case MlDsa87 = 'ml_dsa_87';

        /** The curve a key of the kind is on, or null where it is on none. */
        public function curve(): ?Curve
        {
        }
    }

    /** An elliptic curve a key is on, by the name a JWK's `crv` gives it. */
    enum Curve: string
    {
        case P256 = 'P-256';
        case P384 = 'P-384';

        /** The bytes of one coordinate of a point, and of a private key, on the curve. */
        public function length(): int
        {
        }

        /** The kind of a key on the curve. */
        public function kind(): KeyKind
        {
        }

        /** The ECDSA signature `der`, as X.509 writes one, as `r` and `s` at the length of the curve. */
        public function signatureFromDer(string $der): ?string
        {
        }

        /** The ECDSA signature `fixed`, `r` and `s` at the length of the curve, as DER. */
        public function signatureToDer(string $fixed): ?string
        {
        }
    }

    /**
     * A public key read from a `COSE_Key` by {@see PublicKey::fromCose()}, with the algorithm its
     * `alg` names, which fits it, and how many bytes it took. Nothing in it is a secret.
     */
    final class CoseKey
    {
        private function __construct()
        {
        }

        public function key(): PublicKey
        {
        }

        /** The algorithm the key is for. */
        public function algorithm(): Algorithm
        {
        }

        /** The bytes the key was read from: where what follows it begins. */
        public function length(): int
        {
        }
    }

    /**
     * A public key: what checks a signature, and what is published so that others can. Two keys are
     * equal where they are the same key, however each was written. Only its static methods make one.
     */
    final class PublicKey
    {
        public const int ED25519_LENGTH = 32;
        public const int ML_DSA_44_LENGTH = 1312;
        public const int ML_DSA_65_LENGTH = 1952;
        public const int ML_DSA_87_LENGTH = 2592;
        public const int MOST_RSA_BYTES = 2048;
        public const int FEWEST_RSA_BITS = 2048;
        public const int MOST_RSA_BITS = 8192;
        public const int MOST_KEY_BYTES = 32768;
        public const int MOST_TEXT_BYTES = 65536;

        private function __construct()
        {
        }

        /** @throws KeyError where `der` is no `SubjectPublicKeyInfo` of a key read here */
        public static function fromSpki(#[SensitiveParameter] string $der): self
        {
        }

        /** @throws KeyError where `der` is no PKCS#1 `RSAPublicKey` */
        public static function fromPkcs1(#[SensitiveParameter] string $der): self
        {
        }

        /** @throws KeyError where `text` is not one `PUBLIC KEY` or `RSA PUBLIC KEY` block */
        public static function fromPem(#[SensitiveParameter] string $text): self
        {
        }

        /**
         * The key of the `COSE_Key` that `bytes` start with, in CTAP2's canonical CBOR, with the
         * algorithm its `alg` names and how many bytes it takes.
         *
         * @throws KeyError past its bounds, for no key read here, or an algorithm that does not fit
         */
        public static function fromCose(#[SensitiveParameter] string $bytes): CoseKey
        {
        }

        /**
         * The key of `kind` whose bytes a peer hands over as `raw`.
         *
         * @throws KeyError of {@see Reason::Unsupported} for a shared secret
         */
        public static function raw(KeyKind $kind, #[SensitiveParameter] string $raw): self
        {
        }

        /** @throws KeyError of {@see Reason::Invalid} where `key` is not 32 bytes */
        public static function ed25519(string $key): self
        {
        }

        /** @throws KeyError where the modulus is zero or too long, or the exponent zero */
        public static function rsa(string $modulus, string $exponent): self
        {
        }

        /** @throws KeyError where `point` is no uncompressed point of the curve's length */
        public static function ec(Curve $curve, string $point): self
        {
        }

        /** @throws KeyError where `kind` is not ML-DSA's, or `key` not as long as a key of it */
        public static function mlDsa(KeyKind $kind, string $key): self
        {
        }

        public function kind(): KeyKind
        {
        }

        /** The size of the key in bits. */
        public function bits(): int
        {
        }

        /** Whether a signature is made or checked with the key here. */
        public function takes(): bool
        {
        }

        /** Whether the key is taken, with an RSA modulus of `fewest_bits` bits or more. */
        public function takesFrom(int $fewest_bits): bool
        {
        }

        /** Whether `other` is the same key, however each was written. */
        public function equals(PublicKey $other): bool
        {
        }

        public function toSpki(): string
        {
        }

        /** An RSA key as PKCS#1, or null for a key of another kind. */
        public function toPkcs1(): ?string
        {
        }

        public function toPem(): string
        {
        }

        /** The key as the JWK RFC 7638 hashes for its thumbprint, or null for an ML-DSA key. */
        public function toJwk(): ?string
        {
        }

        /**
         * What a dump shows of it: its kind and its size.
         *
         * @return array{kind: string, bits: int}
         */
        public function __debugInfo(): array
        {
        }
    }

    /**
     * A private key, which signs, held as PKCS#8 in a secret. A dump shows its kind, its name and
     * its redaction, it has no string, it cannot be serialised, and its bytes leave only through
     * {@see PrivateKey::exposePkcs8()} and {@see PrivateKey::exposePem()}. Only its static methods
     * make one.
     */
    final class PrivateKey
    {
        public const int ED25519_SEED_LENGTH = 32;

        /** The name of the secret the key was read from, or null where it has none. */
        public readonly ?string $name;

        private function __construct()
        {
        }

        /** @throws KeyError where `pem` is not one private key's block, or is encrypted */
        public static function fromPem(#[SensitiveParameter] Secret $pem): self
        {
        }

        /** @throws KeyError where `der` is no PKCS#8 key read here */
        public static function fromPkcs8(#[SensitiveParameter] Secret $der): self
        {
        }

        /** @throws KeyError where `der` is no PKCS#1 key of two primes */
        public static function fromPkcs1(#[SensitiveParameter] Secret $der): self
        {
        }

        /** @throws KeyError where `der` is no SEC1 key that names P-256 or P-384 */
        public static function fromSec1(#[SensitiveParameter] Secret $der): self
        {
        }

        /** @throws KeyError where `point` or `private` is not of the curve's length */
        public static function ec(
            Curve $curve,
            #[SensitiveParameter]
            Secret $private,
            #[SensitiveParameter]
            string $point,
        ): self {
        }

        /** @throws KeyError of {@see Reason::Invalid} where `seed` is not 32 bytes */
        public static function ed25519(#[SensitiveParameter] Secret $seed): self
        {
        }

        /**
         * A key of `kind` drawn from `random`, PHP's own where it is left out: the same bytes draw
         * the same key in every language.
         *
         * @throws DrawError of {@see DrawReason::Unsupported} for a kind other than Ed25519 and EC,
         *                   of {@see DrawReason::Unavailable} where the randomizer gives no bytes,
         *                   and of {@see DrawReason::OutOfRange} where no draw is a scalar
         * @throws TypeError for a randomizer of another type
         */
        public static function drawn(KeyKind $kind, ?Randomizer $random = null): self
        {
        }

        /**
         * An RSA key of 2048, 3072, 4096 or 8192 bits, with the exponent 65537.
         *
         * @throws DrawError of {@see DrawReason::UnsupportedBits} for any other size
         */
        public static function drawnRsa(int $bits): self
        {
        }

        public function kind(): KeyKind
        {
        }

        /** How it is shown wherever its bytes would be: `[REDACTED:NAME]`, or `[REDACTED]`. */
        public function redacted(): string
        {
        }

        /** The key as PKCS#8 DER, for the code that hands it on and nothing else. */
        public function exposePkcs8(): string
        {
        }

        /** The key as a `PRIVATE KEY` PEM block, for the file a server reads it from and nothing else. */
        public function exposePem(): string
        {
        }

        /** @throws CryptoError of {@see Failure::Refused} where the key's public point is not its own */
        public function public(): PublicKey
        {
        }

        /** The public key the key carries beside it, as written, or null where it carries none. */
        public function carried(): ?PublicKey
        {
        }

        /**
         * What a dump shows of it: its kind, its name and its redaction.
         *
         * @return array{kind: string, name: ?string, key: string}
         */
        public function __debugInfo(): array
        {
        }
    }

    /** What reads the key a secret holds for signing under an algorithm. */
    final class Key
    {
        private function __construct()
        {
        }

        /**
         * The key `text` holds for `algorithm`, named after the secret: for an HMAC, the bytes of the
         * text; for any other algorithm, the private key of one PEM block.
         *
         * @throws KeyError as {@see SharedKey} or {@see PrivateKey::fromPem()} refuses the text
         */
        public static function read(Algorithm $algorithm, #[SensitiveParameter] Secret $text): SharedKey|PrivateKey
        {
        }
    }

    /** What makes a signature, with aws-lc, as a native process makes one. */
    final class Signer
    {
        private function __construct()
        {
        }

        /**
         * The signature of `message` by `key` under `algorithm`, a secret's key read for it in the
         * one step. ECDSA's and RSA-PSS's draw from the system's source, so each is checked rather
         * than compared.
         *
         * @throws CryptoError of {@see Failure::WrongKey}, {@see Failure::Refused},
         *                     {@see Failure::Unsupported} or {@see Failure::Unread}
         * @throws TypeError for a key of another type
         */
        public static function sign(
            Algorithm $algorithm,
            #[SensitiveParameter]
            SharedKey|PrivateKey|Secret $key,
            #[SensitiveParameter]
            string $message,
        ): string {
        }
    }

    /** What checks a signature, with aws-lc, as a native process checks one. */
    final class Verifier
    {
        private function __construct()
        {
        }

        /**
         * Whether `signature` is the signature of `message` by `key` under `algorithm`.
         *
         * @throws CryptoError of {@see Failure::WrongKey} or {@see Failure::Refused}
         * @throws TypeError for a key of another type
         */
        public static function verify(
            Algorithm $algorithm,
            #[SensitiveParameter]
            SharedKey|PublicKey $key,
            #[SensitiveParameter]
            string $message,
            #[SensitiveParameter]
            string $signature,
        ): bool {
        }
    }

    /** Why no key was drawn, by the name each has in every language. */
    enum DrawReason: string
    {
        /** No key of the kind is drawn: a shared secret, an ML-DSA key, or an RSA key, drawn by its size. */
        case Unsupported = 'unsupported';

        /** The source gave no random bytes. */
        case Unavailable = 'unavailable';

        /** None of the four draws was a scalar of the curve. */
        case OutOfRange = 'out_of_range';

        /** An RSA key of a size that is not drawn: 2048, 3072, 4096 and 8192 bits are. */
        case UnsupportedBits = 'unsupported_bits';
    }

    /**
     * Why no key was drawn. Where the source of random bytes threw, what it threw is the throwable
     * before it. Only the extension makes one.
     */
    final class DrawError extends RuntimeException implements Refusal
    {
        /** Why no key was drawn. */
        public readonly DrawReason $reason;

        private function __construct()
        {
        }

        public function reason(): DrawReason
        {
        }

        /** Why, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
        {
        }
    }
}
