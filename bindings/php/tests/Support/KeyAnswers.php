<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\Curve;
use Lunarlight\Crypto\Jwk;
use Lunarlight\Crypto\Key;
use Lunarlight\Crypto\KeyKind;
use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Crypto\PublicKey;
use Lunarlight\Crypto\SharedKey;
use Lunarlight\Crypto\Signer;
use Lunarlight\Crypto\Verifier;
use Lunarlight\Secret\Secret;
use Random\Randomizer;
use RuntimeException;

/**
 * What the classes of `Lunarlight\Crypto\` answer the vectors of `algorithm/`, `key/`, `cose-key/`,
 * `ecdsa/`, `sign/`, `verify/` and `drawn/`, as the crate's own runner answers them: a key read is
 * the same key once it is written and read again in every form, the bytes a COSE key took hold it
 * alone, and a signature no vector can name, ECDSA's and RSA-PSS's, holds by the public half of the
 * key that made it and for no other message.
 */
final class KeyAnswers
{
    /** What a key drawn signs, and its public half checks. */
    private const string MESSAGE = 'a message a key drawn signs';

    /** The kinds of case answered here, by how a case's name starts. */
    public const array KINDS = ['algorithm/', 'key/', 'cose-key/', 'ecdsa/', 'sign/', 'verify/', 'drawn/'];

    /** What the case `case` of one of {@see self::KINDS} answers. */
    public static function answer(string $case, Input $input): mixed
    {
        return match (true) {
            str_starts_with($case, 'algorithm/') => self::named($input),
            str_starts_with($case, 'key/public/') => self::publicAnswer(self::publicRead($input)),
            str_starts_with($case, 'key/raw/') => self::publicAnswer(PublicKey::raw(
                KeyKind::from($input->text('kind')),
                Decoded::base64($input->text('raw')),
            )),
            str_starts_with($case, 'key/private/') => self::privateAnswer(self::privateRead($input)),
            str_starts_with($case, 'key/read/') => self::keyRead($input),
            str_starts_with($case, 'cose-key/') => self::cose($input),
            str_starts_with($case, 'key/takes/') => PublicKey::rsa(
                Decoded::hex($input->text('modulus')),
                Decoded::hex($input->text('exponent')),
            )->takes(),
            str_starts_with($case, 'ecdsa/from-der/') => self::hexOrNull(
                Curve::from($input->text('curve'))->signatureFromDer(Decoded::hex($input->text('der'))),
            ),
            str_starts_with($case, 'ecdsa/to-der/') => self::hexOrNull(
                Curve::from($input->text('curve'))->signatureToDer(Decoded::hex($input->text('fixed'))),
            ),
            str_starts_with($case, 'sign/') => self::signed($input),
            str_starts_with($case, 'verify/') => self::verified($input),
            str_starts_with($case, 'drawn/') => self::drawn($input),
            default => throw new RuntimeException("no kind of case {$case}"),
        };
    }

    /**
     * The algorithm of `algorithm/`, by each of its names, or null where it names none.
     *
     * @return array{jws: ?string, http: ?string, cose: ?int, key: string, signs: bool}|null
     */
    private static function named(Input $input): ?array
    {
        $found = match (true) {
            $input->has('jws') => Algorithm::fromJws($input->text('jws')),
            $input->has('http') => Algorithm::fromHttp($input->text('http')),
            default => Algorithm::fromCose($input->number('cose')),
        };

        return $found === null ? null : [
            'jws' => $found->jws(),
            'http' => $found->http(),
            'cose' => $found->cose(),
            'key' => $found->key()->value,
            'signs' => $found->signs(),
        ];
    }

    /** The public key of `key/public/`, in the form it names. */
    private static function publicRead(Input $input): PublicKey
    {
        return match ($input->text('form')) {
            'pem' => PublicKey::fromPem($input->text('written')),
            'spki' => PublicKey::fromSpki(Decoded::base64($input->text('written'))),
            'pkcs1' => PublicKey::fromPkcs1(Decoded::base64($input->text('written'))),
            default => Jwk::read(self::json($input->any('written')))->public()
                ?? throw new RuntimeException('a public JWK holds a public key'),
        };
    }

    /**
     * What `key/public/` and `key/raw/` answer of a key read, once it is the same key written and
     * read again in every form.
     *
     * @return array{kind: string, bits: int, jwk: ?string, spki: string}
     */
    private static function publicAnswer(PublicKey $key): array
    {
        self::same($key, PublicKey::fromSpki($key->toSpki()));
        self::same($key, PublicKey::fromPem($key->toPem()));
        $jwk = $key->toJwk();
        if ($jwk !== null) {
            self::same($key, Jwk::read($jwk)->public() ?? throw new RuntimeException('a JWK written is public'));
        }
        $pkcs1 = $key->toPkcs1();
        if ($pkcs1 !== null) {
            self::same($key, PublicKey::fromPkcs1($pkcs1));
        }

        return [
            'kind' => $key->kind()->value,
            'bits' => $key->bits(),
            'jwk' => $jwk,
            'spki' => base64_encode($key->toSpki()),
        ];
    }

    /** That `again` is `key`, however each was written. */
    private static function same(PublicKey $key, PublicKey $again): void
    {
        if (!$key->equals($again) || !$again->equals($key)) {
            throw new RuntimeException('a key read again is another key');
        }
    }

    /** The private key of `key/private/`, in the form it names. */
    private static function privateRead(Input $input): PrivateKey
    {
        $form = $input->text('form');
        if ($form === 'pem') {
            $written = $input->object('written');

            return PrivateKey::fromPem(new Secret(self::armoured($written->text('label'), $written->text('body'))));
        }
        if ($form === 'jwk') {
            return Jwk::readSecret(new Secret(self::json($input->any('written'))))->private()
                ?? throw new RuntimeException('a private JWK holds a private key');
        }
        $der = new Secret(Decoded::base64($input->text('written')));

        return match ($form) {
            'pkcs8' => PrivateKey::fromPkcs8($der),
            'pkcs1' => PrivateKey::fromPkcs1($der),
            default => PrivateKey::fromSec1($der),
        };
    }

    /**
     * What `key/private/` answers of a key read, once it is the same key written in its armour and
     * read again: its kind and its public half's JWK.
     *
     * @return array{kind: string, public: ?string}
     */
    private static function privateAnswer(PrivateKey $key): array
    {
        $again = PrivateKey::fromPem(new Secret($key->exposePem()));
        if ($again->exposePkcs8() !== $key->exposePkcs8()) {
            throw new RuntimeException('a key read again from its armour is another key');
        }

        return ['kind' => $key->kind()->value, 'public' => $key->public()->toJwk()];
    }

    /**
     * The kind of the key `key/read/` reads, named after its secret.
     *
     * @return array{kind: string}
     */
    private static function keyRead(Input $input): array
    {
        $written = $input->any('written');
        $text = \is_string($written)
            ? $written
            : self::armoured(self::field($written, 'label'), self::field($written, 'body'));
        $key = Key::read(self::algorithm($input->text('algorithm')), new Secret($text, 'KEY'));
        if ($key->name !== 'KEY') {
            throw new RuntimeException('a key read is named after its secret');
        }

        return ['kind' => $key instanceof SharedKey ? KeyKind::Shared->value : $key->kind()->value];
    }

    /**
     * The signature of `sign/` in base64, where its algorithm signs the same every time, and
     * otherwise null, once it holds by the public half of the key that made it and for no other
     * message.
     */
    private static function signed(Input $input): ?string
    {
        $algorithm = self::algorithm($input->text('algorithm'));
        $key = Jwk::readSecret(new Secret(self::json($input->any('key'))))->signing();
        $message = self::message($input);
        if ($key === null) {
            throw new RuntimeException('a key that signs has private members');
        }
        $signature = Signer::sign($algorithm, $key, $message);
        $drawn = $algorithm->key() === KeyKind::EcP256 || $algorithm->key() === KeyKind::EcP384
            || str_starts_with($algorithm->value, 'RsaPss');
        if (!$drawn) {
            return base64_encode($signature);
        }
        if (!$key instanceof PrivateKey) {
            throw new RuntimeException('a shared key signs the same every time');
        }
        self::holds($algorithm, $key->public(), $message, $signature);

        return null;
    }

    /** Whether the signature of `verify/` holds, by a JWK or a `SubjectPublicKeyInfo`. */
    private static function verified(Input $input): bool
    {
        $algorithm = self::algorithm($input->text('algorithm'));
        $message = self::message($input);
        $signature = Decoded::base64($input->text('signature'));
        $key = $input->has('spki')
            ? PublicKey::fromSpki(Decoded::base64($input->text('spki')))
            : Jwk::read(self::json($input->any('key')))->verifying();

        return Verifier::verify($algorithm, $key, $message, $signature);
    }

    /**
     * The key of `drawn/`, as PKCS#8 and its public half's `SubjectPublicKeyInfo` in hex, or an RSA
     * key's size and exponent, once it has signed a message its public half checks, and no other.
     *
     * @return array{pkcs8: string, spki: string}|array{bits: int, exponent: string}
     */
    private static function drawn(Input $input): array
    {
        $kind = KeyKind::from($input->text('kind'));
        if ($input->has('bits')) {
            return self::rsaDrawn($input->number('bits'));
        }
        $key = PrivateKey::drawn($kind, new Randomizer(new Handed(Decoded::hex($input->text('drawn')))));
        if ($key->kind() !== $kind || $key->name !== null) {
            throw new RuntimeException('a key drawn is of the kind asked for, and of no secret');
        }
        $public = $key->public();
        $algorithm = match ($kind) {
            KeyKind::EcP256 => Algorithm::EcdsaP256Sha256,
            KeyKind::EcP384 => Algorithm::EcdsaP384Sha384,
            default => Algorithm::Ed25519,
        };
        self::holds($algorithm, $public, self::MESSAGE, Signer::sign($algorithm, $key, self::MESSAGE));

        return ['pkcs8' => bin2hex($key->exposePkcs8()), 'spki' => bin2hex($public->toSpki())];
    }

    /**
     * What `drawn/` answers for an RSA key of `bits` bits: its size and its exponent, once it is
     * read back as itself and has signed a message its public half checks, and no other.
     *
     * @return array{bits: int, exponent: string}
     */
    private static function rsaDrawn(int $bits): array
    {
        $key = PrivateKey::drawnRsa($bits);
        $pkcs8 = $key->exposePkcs8();
        if (
            PrivateKey::fromPkcs8(new Secret($pkcs8))->exposePkcs8() !== $pkcs8
            || PrivateKey::fromPem(new Secret($key->exposePem()))->exposePkcs8() !== $pkcs8
        ) {
            throw new RuntimeException('a key drawn is read back as itself');
        }
        $public = $key->public();
        $carried = $key->carried() ?? throw new RuntimeException('an RSA key carries its public half');
        if ($key->kind() !== KeyKind::Rsa || $key->name !== null || !$carried->equals($public) || !$public->takes()) {
            throw new RuntimeException('a key drawn is an RSA key of no secret, which is taken');
        }
        foreach ([Algorithm::RsaPkcs1Sha256, Algorithm::RsaPssSha256] as $algorithm) {
            self::holds($algorithm, $public, self::MESSAGE, Signer::sign($algorithm, $key, self::MESSAGE));
        }
        $jwk = json_decode($public->toJwk() ?? '', true, flags: JSON_THROW_ON_ERROR);
        \assert(\is_array($jwk) && \is_string($jwk['e']));

        return ['bits' => $public->bits(), 'exponent' => bin2hex(Decoded::base64url($jwk['e']))];
    }

    /** That `signature` holds by `public` for `message`, and for no other message. */
    private static function holds(Algorithm $algorithm, PublicKey $public, string $message, string $signature): void
    {
        if (
            !Verifier::verify($algorithm, $public, $message, $signature)
            || Verifier::verify($algorithm, $public, 'another message', $signature)
        ) {
            throw new RuntimeException("a signature of {$algorithm->value} holds for its message alone");
        }
    }

    /**
     * The key of `cose-key/`, its algorithm by its COSE number, its kind, the bytes it took, which
     * hold the same key alone, and its `SubjectPublicKeyInfo`.
     *
     * @return array{cose: ?int, kind: string, length: int, spki: string}
     */
    private static function cose(Input $input): array
    {
        $bytes = Decoded::hex($input->text('hex'));
        $read = PublicKey::fromCose($bytes);
        $alone = PublicKey::fromCose(substr($bytes, 0, $read->length()));
        if (!$alone->key()->equals($read->key()) || $alone->algorithm() !== $read->algorithm()) {
            throw new RuntimeException('the bytes a COSE key took hold the same key alone');
        }

        return [
            'cose' => $read->algorithm()->cose(),
            'kind' => $read->key()->kind()->value,
            'length' => $read->length(),
            'spki' => base64_encode($read->key()->toSpki()),
        ];
    }

    /** The algorithm JWS names `name`, or where it names none, the one of that name in the crate. */
    public static function algorithm(string $name): Algorithm
    {
        return Algorithm::fromJws($name) ?? Algorithm::from($name);
    }

    /** The message a vector signs: its bytes, or its text as it is. */
    private static function message(Input $input): string
    {
        return $input->has('text') ? $input->text('text') : Decoded::base64($input->text('message'));
    }

    /** The PEM block of `label` around `body`. */
    private static function armoured(string $label, string $body): string
    {
        return "-----BEGIN {$label}-----\n{$body}\n-----END {$label}-----\n";
    }

    /** A JWK a vector writes as an object, as its JSON. */
    private static function json(mixed $key): string
    {
        return json_encode($key, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES);
    }

    /** The text `name` of the object `object`. */
    private static function field(mixed $object, string $name): string
    {
        $value = \is_object($object) ? (get_object_vars($object)[$name] ?? null) : null;

        return \is_string($value) ? $value : throw new RuntimeException("{$name} is no text");
    }

    private static function hexOrNull(?string $bytes): ?string
    {
        return $bytes === null ? null : bin2hex($bytes);
    }
}
