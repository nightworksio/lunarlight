<?php

declare(strict_types=1);

namespace Lunarlight\Crypto\Tests;

use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\Curve;
use Lunarlight\Crypto\Jwk;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Crypto\PublicKey;
use Lunarlight\CryptoRustCrypto\Ed25519;
use Lunarlight\Secret\Secret;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\Vector;
use Lunarlight\Tools\VectorsTestCase;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;
use RuntimeException;

/**
 * Each vector of `vectors/crypto/algorithm/`, `key/`, `ecdsa/` and the Ed25519 cases of `verify/`, answered as the
 * Rust crate's `tests/vectors.rs` describes them. Signing, sealing and every other check of a
 * signature are the ports', whose implementations are Rust's. The Ed25519 cases are answered by
 * `nightworksio/lunarlight-crypto-rustcrypto`, as the Rust runner answers them with the adapter.
 *
 * Where a private key is read, its public half is worked out by OpenSSL, as the Rust runner has
 * the implementation of the ports work it out, and is written as this package writes a public key.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'crypto';

    /** The vector that is answered, whose place says what is asked of its input. */
    private string $case = '';

    /** @return array<string, array{string}> */
    #[Override]
    public static function vectors(): array
    {
        return array_filter(
            Vector::paths(self::COMPONENT),
            self::ours(...),
            ARRAY_FILTER_USE_KEY,
        );
    }

    /** Whether the vector `case` is one this package answers. */
    public static function ours(string $case): bool
    {
        return str_starts_with($case, 'algorithm/')
            || str_starts_with($case, 'key/')
            || str_starts_with($case, 'ecdsa/')
            || str_starts_with($case, 'verify/ed25519/')
            || str_starts_with($case, 'verify/eddsa');
    }

    #[Override]
    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(string $path): void
    {
        $this->case = (string) preg_replace('~^.*/vectors/crypto/~', '', $path);
        parent::testTheVectorIsAnswered($path);
    }

    public function testEveryKindOfCaseIsAnswered(): void
    {
        $cases = array_keys(self::vectors());
        self::assertGreaterThanOrEqual(125, \count($cases));
        foreach ([
            'algorithm/jws/', 'algorithm/http/', 'key/public/', 'key/private/', 'key/takes/', 'ecdsa/from-der/',
            'ecdsa/to-der/', 'verify/ed25519/', 'verify/eddsa',
        ] as $part) {
            self::assertNotEmpty(
                array_filter($cases, static fn(string $case): bool => str_starts_with($case, $part)),
                $part,
            );
        }
    }

    #[Override]
    protected function answer(Input $input): array
    {
        try {
            return ['ok' => match (true) {
                str_starts_with($this->case, 'algorithm/') => self::named($input),
                str_starts_with($this->case, 'key/public/') => self::public($input),
                str_starts_with($this->case, 'key/private/') => self::private($input),
                str_starts_with($this->case, 'key/takes/') => PublicKey::rsa(
                    (string) hex2bin($input->text('modulus')),
                    (string) hex2bin($input->text('exponent')),
                )->takes(),
                str_starts_with($this->case, 'ecdsa/from-der/') => self::hexOrNull(
                    self::curve($input)->signatureFromDer((string) hex2bin($input->text('der'))),
                ),
                str_starts_with($this->case, 'ecdsa/to-der/') => self::hexOrNull(
                    self::curve($input)->signatureToDer((string) hex2bin($input->text('fixed'))),
                ),
                default => self::verify($input),
            }];
        } catch (KeyError $error) {
            return ['error' => $error->kind];
        } catch (WrongKey) {
            return ['error' => 'wrong_key'];
        }
    }

    /** @return ?array{jws: string, http: ?string, key: string} */
    private static function named(Input $input): ?array
    {
        $found = $input->has('jws')
            ? Algorithm::fromJws($input->text('jws'))
            : Algorithm::fromHttp($input->text('http'));

        return $found === null
            ? null
            : ['jws' => $found->jws(), 'http' => $found->http(), 'key' => $found->key()->name()];
    }

    /** @return array<string, mixed> */
    private static function public(Input $input): array
    {
        $written = $input->any('written');
        $key = match ($input->text('form')) {
            'pem' => PublicKey::fromPem(self::text($written)),
            'spki' => PublicKey::fromSpki(self::bytes($written)),
            'pkcs1' => PublicKey::fromPkcs1(self::bytes($written)),
            'jwk' => Jwk::read(self::json($written))->public() ?? throw new RuntimeException('no public key'),
            default => throw new RuntimeException('no form of a public key'),
        };
        // A key that was read is the same key once it is written and read again, in every form it
        // is written in.
        self::assertTrue(PublicKey::fromSpki($key->toSpki())->equals($key));
        self::assertTrue(PublicKey::fromPem($key->toPem())->equals($key));
        self::assertTrue((Jwk::read($key->toJwk())->public() ?? throw new RuntimeException('no key'))->equals($key));
        $pkcs1 = $key->toPkcs1();
        if ($pkcs1 !== null) {
            self::assertTrue(PublicKey::fromPkcs1($pkcs1)->equals($key));
        }

        return [
            'kind' => $key->kind()->name(),
            'bits' => $key->bits(),
            'jwk' => $key->toJwk(),
            'spki' => base64_encode($key->toSpki()),
        ];
    }

    /** @return array<string, string> */
    private static function private(Input $input): array
    {
        $form = $input->text('form');
        if ($form === 'pem') {
            $written = $input->object('written');
            $label = $written->text('label');
            $key = PrivateKey::fromPem(
                Secret::of("-----BEGIN {$label}-----\n{$written->text('body')}\n-----END {$label}-----\n"),
            );
        } else {
            $written = $input->any('written');
            $key = match ($form) {
                'pkcs8' => PrivateKey::fromPkcs8(Secret::of(self::bytes($written))),
                'pkcs1' => PrivateKey::fromPkcs1(Secret::of(self::bytes($written))),
                'sec1' => PrivateKey::fromSec1(Secret::of(self::bytes($written))),
                'jwk' => Jwk::readSecret(Secret::of(self::json($written)))->private()
                    ?? throw new RuntimeException('no private key'),
                default => throw new RuntimeException('no form of a private key'),
            };
        }
        // The key is the same key once it is written in its armour and read again.
        self::assertTrue(PrivateKey::fromPem($key->toPem())->exposePkcs8()->sameAs($key->exposePkcs8()));

        return ['kind' => $key->kind()->name(), 'public' => self::half($key)->toJwk()];
    }

    /** The public half of `key`, as OpenSSL works it out. */
    private static function half(PrivateKey $key): PublicKey
    {
        $read = openssl_pkey_get_private($key->toPem()->expose());
        $details = $read === false ? false : openssl_pkey_get_details($read);
        self::assertIsArray($details);
        foreach (['rsa', 'ec', 'ed25519'] as $type) {
            $numbers = $details[$type] ?? null;
            if (\is_array($numbers)) {
                $number = static fn(string $name): string => \is_string($numbers[$name] ?? null) ? $numbers[$name] : '';

                return match ($type) {
                    'rsa' => PublicKey::rsa($number('n'), $number('e')),
                    'ec' => self::point($key, $number('x'), $number('y')),
                    default => PublicKey::ed25519($number('pub_key')),
                };
            }
        }

        throw new RuntimeException('OpenSSL found no public half');
    }

    private static function point(PrivateKey $key, string $x, string $y): PublicKey
    {
        $curve = $key->kind()->curve() ?? throw new RuntimeException('no curve');
        $length = $curve->length();

        return PublicKey::ec(
            $curve,
            "\x04" . str_pad($x, $length, "\0", STR_PAD_LEFT) . str_pad($y, $length, "\0", STR_PAD_LEFT),
        );
    }

    /** Whether an Ed25519 signature holds, as the port answers it where the key is of the kind the algorithm takes. */
    private static function verify(Input $input): bool
    {
        $algorithm = Algorithm::fromJws($input->text('algorithm')) ?? throw new RuntimeException('no algorithm');
        $key = Jwk::read(self::json($input->any('key')));
        $message = $input->has('text') ? $input->text('text') : self::bytes($input->text('message'));
        $signature = self::bytes($input->text('signature'));
        if (!$algorithm->fits($key->kind())) {
            throw new WrongKey();
        }
        $public = $key->public() ?? throw new RuntimeException('no public key');

        return Ed25519::verifies($public, $message, $signature);
    }

    private static function curve(Input $input): Curve
    {
        return Curve::from($input->text('curve'));
    }

    /** The JWK a vector writes as an object, as its text. */
    private static function json(mixed $value): string
    {
        return json_encode($value, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES);
    }

    private static function hexOrNull(?string $bytes): ?string
    {
        return $bytes === null ? null : bin2hex($bytes);
    }

    private static function text(mixed $value): string
    {
        return \is_string($value) ? $value : throw new RuntimeException('not a text');
    }

    private static function bytes(mixed $value): string
    {
        $bytes = base64_decode(self::text($value), true);

        return \is_string($bytes) ? $bytes : throw new RuntimeException('not base64');
    }
}
