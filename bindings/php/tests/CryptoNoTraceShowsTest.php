<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Crypto;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Handed;
use Lunarlight\Tests\Support\Refusing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Random\Randomizer;
use stdClass;
use Throwable;

/**
 * No refusal of `Lunarlight\Crypto\` shows a credential it was handed (AGENTS.md rule 3): neither
 * its message, nor its trace, nor the arguments of the extension's frames in it, as
 * {@see Refusing::showsNothing()} reads them. The credentials here are made up, and spelled in two
 * halves so that no scanner reads them as real ones. A private key handed where none is taken is
 * a real one, drawn once.
 */
final class CryptoNoTraceShowsTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no refusal may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** The private key the tests of a key handed where none is taken hand over, drawn once. */
    private static ?Crypto\PrivateKey $key = null;

    /** @return array<string, array{Closure(): mixed}> */
    public static function refusals(): array
    {
        return [
            'a subject in no bucket' => [static fn(): mixed => Crypto\Bucket::of('checkout', self::SECRET, 0)],
            'a subject in a share below zero' => [
                static fn(): mixed => Crypto\Bucket::rollout('search', self::SECRET, -1),
            ],
            'a key that is no string' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => new Crypto\SharedKey([self::SECRET]),
            ],
            'a key of no bytes' => [static fn(): mixed => new Crypto\SharedKey('', 'RECORD_KEY')],
            'a message that is no string' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => new Crypto\SharedKey(self::SECRET)->hmac(Crypto\Hash::Sha256, [self::SECRET]),
            ],
            'bytes to hash that are no string' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => Crypto\Hash::Sha256->digest([self::SECRET]),
            ],
            'a value sealed under a key it was not' => [
                static fn(): mixed => new Crypto\SharedKey(self::SECRET, 'RECORD_KEY')
                    ->open(new Crypto\Sealing('app/token/1'), self::SECRET),
            ],
            'a value opened in the earlier form under a key it was not sealed under' => [
                static fn(): mixed => new Crypto\SharedKey(self::SECRET, 'RECORD_KEY')
                    ->openEarlier(new Crypto\Sealing('app/token/1'), self::SECRET),
            ],
            'a sealing key of another length' => [
                static fn(): mixed => new Crypto\SealingKey(self::SECRET . str_repeat('.', 32), 'RECORD_KEY'),
            ],
            'a value opened under a sealing key it was not sealed under' => [
                static fn(): mixed => new Crypto\SealingKey(str_repeat('k', 32))->open('b', self::SECRET),
            ],
            'a value sealed under a sealing key with a randomizer that has no bytes' => [
                static fn(): mixed => new Crypto\SealingKey(str_repeat('k', 32))
                    ->seal('b', self::SECRET, new Randomizer(new Handed(''))),
            ],
            'a value sealed with a randomizer that has no bytes' => [
                static fn(): mixed => new Crypto\SharedKey(self::SECRET)->seal(
                    new Crypto\Sealing('app/token/1'),
                    self::SECRET,
                    new Randomizer(new Handed('')),
                ),
            ],
            'a value sealed with a randomizer of another type' => [
                static fn(): mixed => new Crypto\SharedKey(self::SECRET)->seal(
                    new Crypto\Sealing('app/token/1'),
                    self::SECRET,
                    // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                    new stdClass(),
                ),
            ],
            'a body coded in records too short' => [
                static fn(): mixed => new Crypto\SharedKey(self::SECRET)
                    ->sealCoded(new Crypto\Coding(17), self::SECRET),
            ],
            'a coded body under a key it was not' => [
                static fn(): mixed => new Crypto\SharedKey(self::SECRET)->openCoded(self::SECRET),
            ],
            'a box key of the wrong length' => [
                static fn(): mixed => new Crypto\BoxPrivateKey(self::SECRET, 'BOX_KEY'),
            ],
            'a box sealed for a key it was not' => [
                static fn(): mixed => new Crypto\BoxPrivateKey(str_pad(self::SECRET, 32, '.'))->open(self::SECRET),
            ],
            'a box public key of the wrong length' => [static fn(): mixed => new Crypto\BoxPublicKey(self::SECRET)],
            'a box sealed for a point of small order' => [
                static fn(): mixed => new Crypto\BoxPublicKey(str_repeat("\0", 32))->seal(self::SECRET),
            ],
            'an agreement key of the wrong length' => [
                static fn(): mixed => new Crypto\AgreementPrivateKey(self::SECRET, 'PUSH_KEY'),
            ],
            'an agreement key that is no base64url' => [
                static fn(): mixed => Crypto\AgreementPrivateKey::fromBase64url(
                    new Secret(self::SECRET . '!', 'PUSH_KEY'),
                ),
            ],
            'a scalar of zero' => [
                static fn(): mixed => new Crypto\AgreementPrivateKey(str_repeat("\0", 32))->public(),
            ],
            'a point that is no point' => [
                static fn(): mixed => new Crypto\AgreementPublicKey(str_pad(self::SECRET, 65, '.')),
            ],
            'a point that is no base64url' => [
                static fn(): mixed => Crypto\AgreementPublicKey::fromBase64url(self::SECRET . '!'),
            ],
            'a push message opened by a key it was not for' => [
                static fn(): mixed => new Crypto\AgreementPrivateKey(str_pad(self::SECRET, 32, '.'))
                    ->openPush(new Crypto\AuthSecret(substr(self::SHOWN, 0, 16)), self::SECRET),
            ],
            'an auth secret of the wrong length' => [static fn(): mixed => new Crypto\AuthSecret(self::SECRET, 'AUTH')],
            'an auth secret that is no base64url' => [
                static fn(): mixed => Crypto\Subscription::fromBase64url(
                    'BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4',
                    new Secret(self::SECRET . '!', 'AUTH'),
                ),
            ],
            'a push message too long' => [
                static fn(): mixed => new Crypto\Subscription(
                    Crypto\AgreementPublicKey::fromBase64url(
                        'BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4',
                    ),
                    new Crypto\AuthSecret(substr(self::SHOWN, 0, 16)),
                )->seal(self::SECRET, 4000),
            ],
            'a private key that is no PEM block' => [
                static fn(): mixed => Crypto\PrivateKey::fromPem(new Secret(self::SECRET, 'SIGNING_KEY')),
            ],
            'a private key that is no PKCS#8' => [
                static fn(): mixed => Crypto\PrivateKey::fromPkcs8(new Secret(self::SECRET, 'SIGNING_KEY')),
            ],
            'a private key that is no PKCS#1' => [
                static fn(): mixed => Crypto\PrivateKey::fromPkcs1(new Secret(self::SECRET)),
            ],
            'a private key that is no SEC1' => [
                static fn(): mixed => Crypto\PrivateKey::fromSec1(new Secret(self::SECRET)),
            ],
            'a seed of the wrong length' => [
                static fn(): mixed => Crypto\PrivateKey::ed25519(new Secret(self::SECRET, 'SEED')),
            ],
            'a scalar of the wrong length' => [
                static fn(): mixed => Crypto\PrivateKey::ec(Crypto\Curve::P256, new Secret(self::SECRET), self::SECRET),
            ],
            'a JWK that is no JSON' => [static fn(): mixed => Crypto\Jwk::read('{"kty": "' . self::SECRET)],
            'a secret JWK of no key type' => [
                static fn(): mixed => Crypto\Jwk::readSecret(new Secret('{"kty":"' . self::SECRET . '"}', 'JWK')),
            ],
            'a set of keys that is no JSON' => [static fn(): mixed => Crypto\JwkSet::read('{"keys": "' . self::SECRET)],
            'a set of keys past its limits' => [
                static fn(): mixed => Crypto\JwkSet::read(
                    '{"keys":[{"kty":"oct","k":"' . self::SECRET . '"}]}',
                    new Crypto\Limits()->bytes(8),
                ),
            ],
            'a compact token that is none' => [static fn(): mixed => Crypto\Compact::read(self::SECRET)],
            'a token whose claims are no object' => [
                static fn(): mixed => Crypto\Compact::read(Crypto\Jws::compact(
                    Crypto\Jws::signingInput('{"alg":"HS256"}', '"' . self::SECRET . '"'),
                    self::SECRET,
                )->expose())->unverifiedClaims(),
            ],
            'a token past its bound' => [static fn(): mixed => Crypto\Compact::read(self::SECRET, 4)],
            'a token whose signature is not its key\'s' => [
                static function (): mixed {
                    Crypto\Compact::read(Crypto\Jws::compact(
                        Crypto\Jws::signingInput('{"alg":"HS256"}', self::SECRET),
                        self::SECRET,
                    )->expose())->verify(
                        Crypto\Algorithm::HmacSha256,
                        Crypto\Jwk::readSecret(new Secret('{"kty":"oct","k":"c2VjcmV0"}')),
                    );

                    return null;
                },
            ],
            'a token signed with a key of the wrong kind' => [
                static fn(): mixed => Crypto\Jws::sign(
                    Crypto\Algorithm::Ed25519,
                    new Crypto\SharedKey(self::SECRET),
                    '{"alg":"EdDSA"}',
                    self::SECRET,
                ),
            ],
            'a key read for an algorithm that is none' => [
                static fn(): mixed => Crypto\Key::read(Crypto\Algorithm::Ed25519, new Secret(self::SECRET, 'KEY')),
            ],
            'a message signed with a key of the wrong kind' => [
                static fn(): mixed => Crypto\Signer::sign(
                    Crypto\Algorithm::Ed25519,
                    new Crypto\SharedKey(self::SECRET),
                    self::SECRET,
                ),
            ],
            'a message signed with a secret that holds no key' => [
                static fn(): mixed => Crypto\Signer::sign(
                    Crypto\Algorithm::EcdsaP256Sha256,
                    new Secret(self::SECRET, 'KEY'),
                    self::SECRET,
                ),
            ],
            'a message signed with a text' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => Crypto\Signer::sign(Crypto\Algorithm::HmacSha256, self::SECRET, self::SECRET),
            ],
            'a signature checked with a key of the wrong kind' => [
                static fn(): mixed => Crypto\Verifier::verify(
                    Crypto\Algorithm::Ed25519,
                    new Crypto\SharedKey(self::SECRET),
                    self::SECRET,
                    self::SECRET,
                ),
            ],
            'a signature checked with a text' => [
                static fn(): mixed => Crypto\Verifier::verify(
                    Crypto\Algorithm::HmacSha256,
                    // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                    self::SECRET,
                    self::SECRET,
                    self::SECRET,
                ),
            ],
            'a private key armoured from a text' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => Crypto\Pem::armourPrivate(self::SECRET),
            ],
            'a certificate signed under an algorithm its key does not take' => [
                static fn(): mixed => Crypto\SelfSigned::of([Crypto\Named::dns('db.internal')])
                    ->signedUnder(Crypto\Algorithm::EcdsaP256Sha256)
                    ->sign(Crypto\PrivateKey::ed25519(new Secret(str_pad(self::SHOWN, 32, '.'), 'SIGNING_KEY'))),
            ],
            'an authority signed under an algorithm its key does not take' => [
                static fn(): mixed => Crypto\SelfSignedAuthority::ofAnyName('CA')
                    ->signedUnder(Crypto\Algorithm::EcdsaP256Sha256)
                    ->sign(Crypto\PrivateKey::ed25519(new Secret(str_pad(self::SHOWN, 32, '.'), 'SIGNING_KEY'))),
            ],
            'a token whose certificates are none' => [
                static fn(): mixed => Crypto\Compact::read(Crypto\Jws::compact(
                    Crypto\Jws::signingInput('{"alg":"EdDSA","x5c":["' . self::SECRET . '"]}', self::SECRET),
                    self::SECRET,
                )->expose())->certificates(),
            ],
            'a bundle whose key is not its certificate\'s' => [
                static fn(): mixed => Crypto\Pkcs12::bundled(
                    Crypto\SelfSigned::of([Crypto\Named::dns('localhost')])
                        ->sign(Crypto\PrivateKey::drawn(Crypto\KeyKind::Ed25519)),
                    Crypto\PrivateKey::ed25519(new Secret(str_pad(self::SHOWN, 32, '.'))),
                    Crypto\Bundling::of(new Secret(self::SECRET)),
                ),
            ],
            'a bundle under a password that is no text' => [
                static fn(): mixed => Crypto\Bundling::of(new Secret(self::SECRET . "\xFF")),
            ],
            'a bundle that is none, read by a password' => [
                static fn(): mixed => Crypto\Pkcs12::unbundled(
                    new Secret(self::SECRET),
                    Crypto\Unbundling::of(new Secret(self::SECRET)),
                ),
            ],
            'a bundle read by a password that is no text' => [
                static fn(): mixed => Crypto\Unbundling::of(new Secret(self::SECRET . "\xFF")),
            ],
            'an authority whose certificate is none' => [
                static fn(): mixed => Crypto\Authority::of(
                    Crypto\SelfSigned::of([Crypto\Named::dns('localhost')])
                        ->sign(Crypto\PrivateKey::drawn(Crypto\KeyKind::Ed25519)),
                    Crypto\PrivateKey::ed25519(new Secret(str_pad(self::SHOWN, 32, '.'))),
                ),
            ],
            'a password hash that is no form' => [
                static fn(): mixed => Crypto\PasswordHash::read(self::SECRET),
            ],
            'a password bcrypt does not read' => [
                static fn(): mixed => Crypto\PasswordHash::salted(
                    Crypto\Hashing::bcrypt(4)->belowFloor(),
                    new Secret(self::SECRET . "\0"),
                    str_repeat("\x01", Crypto\PasswordHash::SALT_LENGTH),
                ),
            ],
            'a salt no hash is made with' => [
                static fn(): mixed => Crypto\PasswordHash::salted(
                    Crypto\Hashing::bcrypt(4)->belowFloor(),
                    new Secret('a'),
                    self::SECRET,
                ),
            ],
            'a VAPID key of another curve' => [
                static fn(): mixed => Crypto\VapidKey::of(
                    Crypto\PrivateKey::ed25519(new Secret(str_pad(self::SHOWN, 32, '.'), 'VAPID_KEY')),
                ),
            ],
            'a VAPID key whose scalar is no base64url' => [
                static fn(): mixed => Crypto\VapidKey::fromBase64url(
                    'BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8',
                    new Secret(self::SECRET . '!', 'VAPID_KEY'),
                ),
            ],
            'a VAPID token that is no text' => [
                static fn(): mixed => Crypto\Vapid::authorization(
                    new Secret(self::SECRET . "\xFF"),
                    Crypto\VapidKey::of(Crypto\PrivateKey::drawn(Crypto\KeyKind::EcP256)),
                ),
            ],
            'a key drawn from too few bytes' => [
                static fn(): mixed => Crypto\PrivateKey::drawn(
                    Crypto\KeyKind::Ed25519,
                    new Randomizer(new Handed(self::SHOWN)),
                ),
            ],
        ];
    }

    /** @param Closure(): mixed $refused */
    #[DataProvider('refusals')]
    public function testNoTraceShowsWhatItWasHanded(Closure $refused): void
    {
        Refusing::showsNothing($refused, self::SECRET, self::SHOWN);
    }

    /**
     * Each method that refuses a private key on purpose, or reads bytes that may be one, handed a real
     * key: its `PRIVATE KEY` block, or its PKCS#8 DER.
     *
     * @return array<string, array{Closure(): mixed}>
     */
    public static function handedAKey(): array
    {
        return [
            'a private block unarmoured' => [static fn(): mixed => Crypto\Pem::unarmour(self::pem())],
            'a private key armoured' => [static fn(): mixed => Crypto\Pem::armour('PRIVATE KEY', self::der())],
            'a private block read as a public key' => [static fn(): mixed => Crypto\PublicKey::fromPem(self::pem())],
            'PKCS#8 read as a SubjectPublicKeyInfo' => [static fn(): mixed => Crypto\PublicKey::fromSpki(self::der())],
            'PKCS#8 read as PKCS#1' => [static fn(): mixed => Crypto\PublicKey::fromPkcs1(self::der())],
            'PKCS#8 read as a COSE key' => [static fn(): mixed => Crypto\PublicKey::fromCose(self::der())],
            'PKCS#8 read as the bytes of a key' => [
                static fn(): mixed => Crypto\PublicKey::raw(Crypto\KeyKind::Ed25519, self::der()),
            ],
            'PKCS#8 read as a certificate' => [static fn(): mixed => Crypto\Certificate::read(self::der())],
            // What reads and writes DER refuses nothing it is handed, so each is handed one argument
            // more than it takes, or one it does not take, which it refuses in its own frame.
            'PKCS#8 handed to a reader' => [
                // @phpstan-ignore arguments.count (one too many, so that the call is refused)
                static fn(): mixed => new Crypto\DerReader(self::der(), 1),
            ],
            'PKCS#8 read whole' => [
                // @phpstan-ignore arguments.count (one too many, so that the call is refused)
                static fn(): mixed => Crypto\Der::whole(self::der(), Crypto\Tag::explicit(0), 1),
            ],
            'PKCS#8 read as an integer' => [
                // @phpstan-ignore arguments.count (one too many, so that the call is refused)
                static fn(): mixed => Crypto\Der::unsigned(self::der(), 1),
            ],
            'PKCS#8 read as a bit string' => [
                // @phpstan-ignore arguments.count (one too many, so that the call is refused)
                static fn(): mixed => Crypto\Der::bits(self::der(), 1),
            ],
            'PKCS#8 written as an integer' => [
                // @phpstan-ignore arguments.count (one too many, so that the call is refused)
                static fn(): mixed => Crypto\Der::integer(self::der(), 1),
            ],
            'PKCS#8 written in an element' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => Crypto\Der::write(Crypto\Tag::explicit(0), self::der(), []),
            ],
        ];
    }

    /**
     * No part of a private key handed where none is taken is in the trace of its refusal: neither in
     * its frames' arguments nor in the trace as a string, which here writes each argument whole.
     *
     * @param Closure(): mixed $refused
     */
    #[DataProvider('handedAKey')]
    public function testNoTraceShowsAPrivateKeyItRefuses(Closure $refused): void
    {
        $previous = ini_set('zend.exception_ignore_args', '0');
        $length = ini_set('zend.exception_string_param_max_len', '1000000');
        try {
            $refused();
            self::fail('it was not refused');
        } catch (Throwable $thrown) {
            for ($exception = $thrown; $exception !== null; $exception = $exception->getPrevious()) {
                $trace = $exception->getTraceAsString();
                $arguments = '';
                foreach ($exception->getTrace() as $frame) {
                    if (str_starts_with($frame['class'] ?? '', 'Lunarlight\\')) {
                        $arguments .= print_r($frame['args'] ?? [], true);
                    }
                }
                self::assertNotSame('', $arguments, 'the frame of the refusal keeps its arguments');
                foreach (self::keyParts() as $part) {
                    self::assertStringNotContainsString($part, $exception->getMessage());
                    self::assertStringNotContainsString(self::escaped($part), $trace);
                    self::assertStringNotContainsString($part, $arguments);
                }
            }
        } finally {
            ini_set('zend.exception_ignore_args', (string) $previous);
            ini_set('zend.exception_string_param_max_len', (string) $length);
        }
    }

    /** The key {@see self::pem()} and {@see self::der()} write, drawn once. */
    private static function key(): Crypto\PrivateKey
    {
        return self::$key ??= Crypto\PrivateKey::drawn(Crypto\KeyKind::Ed25519);
    }

    /** The key's `PRIVATE KEY` block. */
    private static function pem(): string
    {
        return self::key()->exposePem();
    }

    /** The key's PKCS#8 DER. */
    private static function der(): string
    {
        return self::key()->exposePkcs8();
    }

    /**
     * What no trace may hold of the key: each line of its block's body, and its seed, the last 32
     * bytes of its PKCS#8.
     *
     * @return list<string>
     */
    private static function keyParts(): array
    {
        $body = array_filter(
            explode("\n", self::pem()),
            static fn(string $line): bool => $line !== '' && !str_starts_with($line, '-----'),
        );

        return [...array_values($body), substr(self::der(), -32)];
    }

    /** `bytes` as a trace writes a string argument: each byte outside printable ASCII escaped. */
    private static function escaped(string $bytes): string
    {
        return (string) preg_replace_callback(
            '/[^\x20-\x5b\x5d-\x7e]/',
            static fn(array $byte): string => match ($byte[0]) {
                "\n" => '\n',
                "\r" => '\r',
                "\t" => '\t',
                "\f" => '\f',
                "\v" => '\v',
                '\\' => '\\\\',
                "\e" => '\e',
                default => \sprintf('\x%02X', \ord($byte[0])),
            },
            $bytes,
        );
    }
}
