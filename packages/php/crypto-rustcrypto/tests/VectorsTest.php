<?php

declare(strict_types=1);

namespace Lunarlight\CryptoRustCrypto\Tests;

use Closure;
use DateTimeImmutable;
use LogicException;
use Lunarlight\Crypto\AgreementPrivateKey;
use Lunarlight\Crypto\AgreementPublicKey;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\AuthSecret;
use Lunarlight\Crypto\Base64Url;
use Lunarlight\Crypto\Claims;
use Lunarlight\Crypto\Compact;
use Lunarlight\Crypto\CryptoError;
use Lunarlight\Crypto\Jwk;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Crypto\PublicKey;
use Lunarlight\Crypto\SharedKey;
use Lunarlight\Crypto\Subject;
use Lunarlight\Crypto\Subscription;
use Lunarlight\Crypto\Vapid;
use Lunarlight\Crypto\VapidError;
use Lunarlight\Crypto\VapidKey;
use Lunarlight\CryptoRustCrypto\Agreement;
use Lunarlight\CryptoRustCrypto\Ecdsa;
use Lunarlight\CryptoRustCrypto\Ed25519;
use Lunarlight\CryptoRustCrypto\Push;
use Lunarlight\Secret\Secret;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\Vector;
use Lunarlight\Tools\VectorsTestCase;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;
use RuntimeException;

/**
 * Each vector this package answers for the crypto package, as the Rust adapter answers them for
 * the core crate: the Ed25519 cases of `vectors/crypto/verify/`, the ECDSA cases of `sign/`, and
 * every case of `agree/`, `agreement-public/`, `push-seal/`, `push-open/`, `coded-seal/`,
 * `coded-open/` and `vapid/token/`, each as the Rust crate's `tests/vectors.rs` describes it. An
 * ECDSA signature is random, so it is checked by the key's public half and not compared. A case of
 * any other kind is no answer of this package's, and is refused rather than answered as one it
 * resembles.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'crypto';

    /** The Ed25519 cases of `verify/`, by how their place starts. */
    private const array ED25519 = ['verify/ed25519/', 'verify/eddsa'];

    /** The ECDSA cases of `sign/` and VAPID's tokens, by how their place starts. */
    private const array SIGNED = ['sign/es', 'vapid/token/'];

    /** What each kind of case of the agreement, the push messages and the coding reads of its input. */
    private const array FIELDS = [
        'agree' => ['private', 'public'],
        'agreement-public' => ['private'],
        'push-seal' => ['public', 'auth', 'plain', 'padding', 'drawn'],
        'push-open' => ['private', 'auth', 'sealed'],
        'coded-seal' => ['under', 'record_size', 'key_id', 'plain', 'drawn'],
        'coded-open' => ['under', 'sealed'],
    ];

    /** The vector that is answered, whose place says what is asked of its input. */
    private string $case = '';

    /** @return array<string, array{string}> */
    #[Override]
    public static function vectors(): array
    {
        return array_filter(Vector::paths(self::COMPONENT), self::ours(...), ARRAY_FILTER_USE_KEY);
    }

    /** Whether the vector `case` is one this package answers. */
    public static function ours(string $case): bool
    {
        return self::ed25519($case)
            || self::signed($case) !== null
            || \array_key_exists(explode('/', $case)[0], self::FIELDS);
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
        $kinds = array_map(static fn(string $kind): string => "{$kind}/", array_keys(self::FIELDS));
        foreach ([...self::ED25519, ...self::SIGNED, ...$kinds] as $part) {
            self::assertNotEmpty(
                array_filter($cases, static fn(string $case): bool => str_starts_with($case, $part)),
                $part,
            );
        }
    }

    /** A case of a kind this package does not answer is refused, so a new kind is not answered as another. */
    public function testACaseOfAnotherKindIsRefused(): void
    {
        $this->case = 'sign/hs256';
        $this->expectException(LogicException::class);
        $this->answer(Vector::read(array_values(self::vectors())[0][0])->input);
    }

    #[Override]
    protected function answer(Input $input): array
    {
        if (self::ed25519($this->case)) {
            try {
                return ['ok' => self::verify($input)];
            } catch (KeyError $error) {
                return ['error' => $error->kind];
            } catch (WrongKey) {
                return ['error' => 'wrong_key'];
            }
        }
        $signed = self::signed($this->case);
        if ($signed !== null) {
            try {
                return ['ok' => $signed === 'sign/es' ? self::ecdsa($input) : self::vapid($input)];
            } catch (KeyError|CryptoError|VapidError $error) {
                return ['error' => $error->kind];
            } catch (WrongKey) {
                return ['error' => 'wrong_key'];
            }
        }
        $kind = explode('/', $this->case)[0];
        $fields = self::FIELDS[$kind] ?? throw new LogicException("no case of {$this->case} is answered here");
        // Every field is read before any is made into a key, so a key refused first leaves none unread.
        $read = [];
        foreach ($fields as $name) {
            $read[$name] = match ($name) {
                'padding', 'record_size' => $input->number($name),
                'drawn' => (string) hex2bin($input->text($name)),
                default => (string) base64_decode($input->text($name), true),
            };
        }
        try {
            return ['ok' => base64_encode(self::answered($kind, $read))];
        } catch (KeyError|CryptoError $error) {
            return ['error' => $error->kind];
        }
    }

    /** Whether the vector `case` is an Ed25519 case of `verify/`. */
    private static function ed25519(string $case): bool
    {
        foreach (self::ED25519 as $part) {
            if (str_starts_with($case, $part)) {
                return true;
            }
        }

        return false;
    }

    /** The part of {@see self::SIGNED} the vector `case` starts with, where it starts with one. */
    private static function signed(string $case): ?string
    {
        foreach (self::SIGNED as $part) {
            if (str_starts_with($case, $part)) {
                return $part;
            }
        }

        return null;
    }

    /** What an ECDSA case of `sign/` answers: nothing, once its signature holds by its key's public half. */
    private static function ecdsa(Input $input): null
    {
        $algorithm = Algorithm::fromJws($input->text('algorithm')) ?? throw new RuntimeException('no algorithm');
        $json = json_encode($input->any('key'), JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES);
        $key = Jwk::readSecret(Secret::of($json));
        $private = $key->private() ?? throw new RuntimeException('no private key');
        $message = self::bytes($input->text('message'));
        $signature = Ecdsa::signed($algorithm, $private, $message) ?? throw new WrongKey();
        self::holds($algorithm, $key->public() ?? throw new RuntimeException('no public key'), $message, $signature);

        return null;
    }

    /**
     * What a case of `vapid/token/` answers: the texts the token signs, once its signature holds by
     * the key's public half and the authorization carries it.
     *
     * @return array{header: string, claims: string}
     */
    private static function vapid(Input $input): array
    {
        // Every field is read before any is made into a value, so one refused first leaves none unread.
        $written = $input->object('key');
        [$public, $private] = [$written->text('public'), $written->text('private')];
        [$audience, $contact, $now] = [$input->text('audience'), $input->text('subject'), $input->text('now')];
        $lifetime = $input->has('lifetime') ? $input->number('lifetime') : Vapid::LIFETIME;
        $key = VapidKey::fromBase64Url($public, Secret::of($private));
        $claims = Claims::of($audience, Subject::of($contact), new DateTimeImmutable($now), $lifetime);
        $sign = static fn(Algorithm $algorithm, SharedKey|PrivateKey $with, string $message): string => (
            $with instanceof PrivateKey ? Ecdsa::signed($algorithm, $with, $message) : null
        ) ?? throw new WrongKey();
        $token = Vapid::token($sign, $key, $claims);
        $read = Compact::read($token->expose());
        self::holds(Algorithm::EcdsaP256Sha256, $key->public(), $read->signingInput(), $read->signature());
        self::assertSame(
            "vapid t={$token->expose()}, k={$key->applicationServerKey()}",
            Vapid::authorization($token, $key)->expose(),
        );
        [$header] = explode('.', $read->signingInput());

        return ['header' => Base64Url::decoded($header) ?? '', 'claims' => $read->payload()];
    }

    /** Asserts that `signature` is `public`'s of `message` under `algorithm`, and of no other message. */
    private static function holds(Algorithm $algorithm, PublicKey $public, string $message, string $signature): void
    {
        $curve = $algorithm->key()->curve() ?? throw new RuntimeException('no curve');
        $der = $curve->signatureToDer($signature) ?? '';
        self::assertSame(1, openssl_verify($message, $der, $public->toPem(), $algorithm->hash()));
        self::assertSame(0, openssl_verify('another message', $der, $public->toPem(), $algorithm->hash()));
    }

    /** Whether an Ed25519 signature holds, as the port answers it where the key is of the kind the algorithm takes. */
    private static function verify(Input $input): bool
    {
        $algorithm = Algorithm::fromJws($input->text('algorithm')) ?? throw new RuntimeException('no algorithm');
        $key = Jwk::read(json_encode($input->any('key'), JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES));
        $message = $input->has('text') ? $input->text('text') : self::bytes($input->text('message'));
        $signature = self::bytes($input->text('signature'));
        if (!$algorithm->fits($key->kind())) {
            throw new WrongKey();
        }
        $public = $key->public() ?? throw new RuntimeException('no public key');

        return Ed25519::verifies($public, $message, $signature);
    }

    /** @param array<string, string|int> $read */
    private static function answered(string $kind, array $read): string
    {
        $text = static fn(string $name): string => (string) $read[$name];
        $number = static fn(string $name): int => (int) $read[$name];
        $private = static fn(): AgreementPrivateKey => AgreementPrivateKey::of(Secret::of($text('private')));
        $auth = static fn(): AuthSecret => AuthSecret::of(Secret::of($text('auth')));
        $shared = static fn(): SharedKey => SharedKey::of(Secret::of($text('under')));

        return match ($kind) {
            'agree' => Agreement::agreed($private(), AgreementPublicKey::of($text('public')))->expose(),
            'agreement-public' => Agreement::agreementPublic($private())->bytes,
            'push-seal' => Push::sealedPush(
                new Subscription(AgreementPublicKey::of($text('public')), $auth()),
                $text('plain'),
                $number('padding'),
                self::drawing($text('drawn')),
            ),
            'push-open' => Push::openedPush($private(), $auth(), $text('sealed'))->expose(),
            'coded-seal' => Push::sealedCoded(
                $shared(),
                $number('record_size'),
                $text('key_id'),
                $text('plain'),
                self::drawing($text('drawn')),
            ),
            'coded-open' => Push::openedCoded($shared(), $text('sealed'))->expose(),
            default => throw new LogicException("no case of {$kind} is answered here"),
        };
    }

    /** @return Closure(int): string what hands out the bytes `drawn`, in order, and no more */
    private static function drawing(string $drawn): Closure
    {
        return static function (int $count) use (&$drawn): string {
            if (\strlen($drawn) < $count) {
                throw new RuntimeException('no more bytes were drawn');
            }
            $bytes = substr($drawn, 0, $count);
            $drawn = substr($drawn, $count);

            return $bytes;
        };
    }

    private static function bytes(string $text): string
    {
        $bytes = base64_decode($text, true);

        return \is_string($bytes) ? $bytes : throw new RuntimeException('not base64');
    }
}
