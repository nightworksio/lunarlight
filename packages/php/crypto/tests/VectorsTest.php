<?php

declare(strict_types=1);

namespace Lunarlight\Crypto\Tests;

use LogicException;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\Bucket;
use Lunarlight\Crypto\Compact;
use Lunarlight\Crypto\Curve;
use Lunarlight\Crypto\Der;
use Lunarlight\Crypto\Digest;
use Lunarlight\Crypto\Framing;
use Lunarlight\Crypto\Jwk;
use Lunarlight\Crypto\JwkSet;
use Lunarlight\Crypto\JwsError;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Crypto\Limits;
use Lunarlight\Crypto\Parts;
use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Crypto\PublicKey;
use Lunarlight\Crypto\SharedKey;
use Lunarlight\Crypto\Subject;
use Lunarlight\Crypto\VapidError;
use Lunarlight\Crypto\VapidKey;
use Lunarlight\Secret\Secret;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\Vector;
use Lunarlight\Tools\VectorsTestCase;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;
use RuntimeException;
use stdClass;

/**
 * Each vector of `vectors/crypto/algorithm/`, `der/`, `cose-key/`, `key/`, `ecdsa/`, `jwk-set/`, `jws/`, `claims/`,
 * `vapid/key/`, `vapid/subject/`, `parts/`, `digest/`, `bucket/` and `rollout/`, answered as the Rust crate's
 * `tests/vectors.rs` describes them. Signing, sealing and every check of a signature are the
 * ports': the Ed25519 cases of `verify/`, the agreement, the push messages, the coding and VAPID's
 * tokens are answered by `nightworksio/lunarlight-crypto-rustcrypto`'s own runner, as the Rust
 * adapter answers them for the core crate. A case of any other kind is refused rather than
 * answered as one it resembles.
 *
 * The cases of `x509/read/`, `x509/chain/` and `x5c/` are passed over: PHP reaches certificates
 * through the extension alone, and this package, which the extension replaces, does not read them.
 * So are `der-write/` and `pem/`, the writers and the armour the crate makes public, and the
 * tokens of `jws/` whose header marks a member as critical, which the crate refuses as `critical`.
 *
 * Where a private key is read, its public half is worked out by OpenSSL, as the Rust runner has
 * the implementation of the ports work it out, and is written as this package writes a public key.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'crypto';

    /** The cases passed over, by the start of their paths. */
    protected const array PASSED_OVER = ['jws/critical-'];

    /** The vector that is answered, whose place says what is asked of its input. */
    private string $case = '';

    /** @return array<string, array{string}> */
    #[Override]
    public static function vectors(): array
    {
        return array_filter(
            parent::vectors(),
            self::ours(...),
            ARRAY_FILTER_USE_KEY,
        );
    }

    /** Whether the vector `case` is one this package answers. */
    public static function ours(string $case): bool
    {
        return str_starts_with($case, 'algorithm/')
            || str_starts_with($case, 'der/')
            || str_starts_with($case, 'cose-key/')
            || str_starts_with($case, 'key/')
            || str_starts_with($case, 'ecdsa/')
            || str_starts_with($case, 'jwk-set/')
            || str_starts_with($case, 'jws/')
            || str_starts_with($case, 'claims/')
            || str_starts_with($case, 'vapid/key/')
            || str_starts_with($case, 'vapid/subject/')
            || str_starts_with($case, 'parts/')
            || str_starts_with($case, 'digest/')
            || str_starts_with($case, 'bucket/')
            || str_starts_with($case, 'rollout/');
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
        foreach ([
            'algorithm/jws/', 'algorithm/http/', 'algorithm/cose/', 'der/', 'cose-key/', 'key/public/', 'key/private/',
            'key/takes/', 'ecdsa/from-der/', 'ecdsa/to-der/', 'jwk-set/', 'jws/', 'claims/', 'vapid/key/',
            'vapid/subject/', 'parts/', 'digest/', 'bucket/', 'rollout/',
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
                str_starts_with($this->case, 'der/') => self::der((string) hex2bin($input->text('hex'))),
                str_starts_with($this->case, 'cose-key/') => self::cose((string) hex2bin($input->text('hex'))),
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
                str_starts_with($this->case, 'jwk-set/') => self::set($input),
                str_starts_with($this->case, 'jws/') => self::token($input),
                str_starts_with($this->case, 'claims/') => Compact::read($input->text('token'))->unverifiedClaims(),
                str_starts_with($this->case, 'vapid/key/') => self::vapid($input),
                str_starts_with($this->case, 'vapid/subject/') => Subject::of($input->text('subject'))->text,
                str_starts_with($this->case, 'parts/') => self::parts($input),
                str_starts_with($this->case, 'digest/') => self::written(Digest::of(
                    $input->has('hex') ? (string) hex2bin($input->text('hex')) : $input->text('text'),
                )),
                str_starts_with($this->case, 'bucket/') => Bucket::of(
                    $input->text('experiment'),
                    $input->text('subject'),
                    $input->number('count'),
                ),
                str_starts_with($this->case, 'rollout/') => Bucket::rollout(
                    $input->text('name'),
                    $input->text('subject'),
                    $input->number('percent'),
                ),
                default => throw new LogicException("no case of {$this->case} is answered here"),
            }];
        } catch (KeyError|JwsError|VapidError $error) {
            return ['error' => $error->kind];
        }
    }

    /** A case of a kind this package does not answer is refused, so a new kind is not answered as another. */
    public function testACaseOfAnotherKindIsRefused(): void
    {
        $this->case = 'verify/eddsa';
        $this->expectException(LogicException::class);
        $this->answer(Vector::read(array_values(self::vectors())[0][0])->input);
    }

    /** @return array{hex: string, half: string} the digest of `parts/`, whole and half */
    private static function parts(Input $input): array
    {
        $parts = new Parts(Framing::from($input->text('framing')), $input->maybe('tag'));
        foreach ($input->texts('parts') as $part) {
            $parts->part($part);
        }

        return self::written($parts->digest());
    }

    /** @return array{hex: string, half: string} `digest` whole and half */
    private static function written(Digest $digest): array
    {
        return ['hex' => $digest->hex(), 'half' => $digest->halfHex()];
    }

    /** @return array{keys: list<array{id: ?string, kind: string}>, skipped: list<?string>} */
    private static function set(Input $input): array
    {
        $written = $input->has('text') ? $input->text('text') : self::json($input->any('set'));
        $limits = $input->has('limits') ? $input->object('limits') : null;
        $set = $limits === null
            ? JwkSet::read($written)
            : JwkSet::read($written, new Limits()->bytes($limits->number('bytes'))->keys($limits->number('keys')));
        $members = $input->has('set') ? $input->any('set') : null;
        $keys = $members instanceof stdClass ? ($members->keys ?? null) : null;
        $listed = \is_array($keys) ? $keys : [];
        $skipped = [];
        foreach ($listed as $member) {
            try {
                Jwk::read(self::json($member));
            } catch (KeyError) {
                $id = $member instanceof stdClass ? ($member->kid ?? null) : null;
                $skipped[] = \is_string($id) ? $id : null;
            }
        }
        // Each member is read or passed over, and what was passed over is known by its id.
        self::assertSame(\count($skipped), $set->skipped());
        foreach (array_filter($skipped, \is_string(...)) as $id) {
            self::assertTrue($set->skips($id));
        }

        return [
            'keys' => array_map(self::described(...), $set->keys()),
            'skipped' => $skipped,
        ];
    }

    /** @return array{algorithm: string, key: array{id: ?string, kind: string}, payload: string} */
    private static function token(Input $input): array
    {
        $accepted = array_map(
            static fn(mixed $name): Algorithm => Algorithm::fromJws(\is_string($name) ? $name : '')
                ?? throw new RuntimeException('no algorithm is named so'),
            array_values((array) $input->any('accepted')),
        );
        $keys = JwkSet::read(self::json($input->any('jwks')));
        $verify = $input->has('verify') && $input->any('verify') === true;
        $token = $input->has('most')
            ? Compact::read($input->text('token'), $input->number('most'))
            : Compact::read($input->text('token'));
        $algorithm = $token->algorithm($accepted);
        $key = $token->key($keys, $algorithm);
        if ($verify) {
            $token->verify(self::hmac(...), $algorithm, $key);
        }

        return [
            'algorithm' => $algorithm->name(),
            'key' => self::described($key),
            'payload' => base64_encode($token->payload()),
        ];
    }

    /**
     * Whether `signature` is the HMAC over SHA-256 of `message` under `key`: the cases that check a
     * signature are signed with HS256, which needs no implementation of the ports, whose code is
     * another package's.
     */
    private static function hmac(
        Algorithm $algorithm,
        SharedKey|PublicKey $key,
        string $message,
        string $signature,
    ): bool {
        if ($algorithm !== Algorithm::HmacSha256 || !$key instanceof SharedKey) {
            throw new LogicException('a case that checks a signature is signed with HS256');
        }

        return hash_equals(hash_hmac('sha256', $message, $key->secret()->expose()), bin2hex($signature));
    }

    /** @return array{id: ?string, kind: string} */
    private static function described(Jwk $key): array
    {
        return ['id' => $key->id(), 'kind' => $key->kind()->name()];
    }

    /** @return ?array{jws: ?string, http: ?string, cose: ?int, key: string, signs: bool} */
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
            'key' => $found->key()->name(),
            'signs' => $found->signs(),
        ];
    }

    /**
     * What `der/` answers: the elements the reader hands out one after another, and what it left.
     *
     * @return array{
     *     elements: list<array{class: string, constructed: bool, number: int, content: string}>,
     *     rest: string,
     * }
     */
    private static function der(string $bytes): array
    {
        $reader = new Der($bytes);
        $elements = [];
        for ($element = $reader->any(); $element !== null; $element = $reader->any()) {
            $elements[] = [
                'class' => Der::tagClass($element->tag)->value,
                'constructed' => Der::tagConstructed($element->tag),
                'number' => Der::tagNumber($element->tag),
                'content' => bin2hex($element->content),
            ];
        }

        return ['elements' => $elements, 'rest' => bin2hex($reader->rest())];
    }

    /**
     * What `cose-key/` answers: the key, its algorithm's number, and the bytes it took.
     *
     * @return array{cose: ?int, kind: string, length: int, spki: string}
     */
    private static function cose(string $bytes): array
    {
        $read = PublicKey::fromCose($bytes);
        // The bytes it took hold the same key alone.
        $alone = PublicKey::fromCose(substr($bytes, 0, $read->length));
        self::assertTrue($alone->key->equals($read->key));
        self::assertSame($read->algorithm, $alone->algorithm);

        return [
            'cose' => $read->algorithm->cose(),
            'kind' => $read->key->kind()->name(),
            'length' => $read->length,
            'spki' => base64_encode($read->key->toSpki()),
        ];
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
        $jwk = $key->toJwk();
        if ($jwk !== null) {
            self::assertTrue((Jwk::read($jwk)->public() ?? throw new RuntimeException('no key'))->equals($key));
        }
        $pkcs1 = $key->toPkcs1();
        if ($pkcs1 !== null) {
            self::assertTrue(PublicKey::fromPkcs1($pkcs1)->equals($key));
        }

        return [
            'kind' => $key->kind()->name(),
            'bits' => $key->bits(),
            'jwk' => $jwk,
            'spki' => base64_encode($key->toSpki()),
        ];
    }

    /** @return array<string, string> */
    private static function private(Input $input): array
    {
        $key = self::privateKey($input);
        // The key is the same key once it is written in its armour and read again.
        self::assertTrue(PrivateKey::fromPem($key->toPem())->exposePkcs8()->sameAs($key->exposePkcs8()));

        $public = self::half($key)->toJwk() ?? throw new RuntimeException('a private key has a JWK');

        return ['kind' => $key->kind()->name(), 'public' => $public];
    }

    /** The application server key a vector writes, as its `applicationServerKey`. */
    private static function vapid(Input $input): string
    {
        if ($input->text('form') === 'pair') {
            $written = $input->object('written');
            $key = VapidKey::fromBase64Url($written->text('public'), Secret::of($written->text('private')));
        } else {
            $key = VapidKey::of(self::privateKey($input));
        }
        // A key is the same key once its private half is read again.
        self::assertTrue(VapidKey::of($key->private())->public()->equals($key->public()));

        return $key->applicationServerKey();
    }

    /** The private key a vector writes in one of the forms a key is read from. */
    private static function privateKey(Input $input): PrivateKey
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

        return $key;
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
