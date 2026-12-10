<?php

declare(strict_types=1);

namespace Lunarlight\Crypto\Tests;

use DateTimeImmutable;
use LogicException;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\Base64Url;
use Lunarlight\Crypto\Claims;
use Lunarlight\Crypto\Compact;
use Lunarlight\Crypto\Jwk;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Crypto\KeyKind;
use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Crypto\SharedKey;
use Lunarlight\Crypto\Subject;
use Lunarlight\Crypto\Vapid;
use Lunarlight\Crypto\VapidError;
use Lunarlight\Crypto\VapidKey;
use Lunarlight\Crypto\VapidReason;
use Lunarlight\Secret\Secret;
use Lunarlight\Tools\Tables;
use PHPUnit\Framework\TestCase;
use RuntimeException;

/** An application server's VAPID key, contact and token, made as the crate makes them. */
final class VapidTest extends TestCase
{
    /** The public point of RFC 7515 A.3's key, in base64url. */
    private const string POINT = 'BH_Nzidw9sRdQYPL7m_bS3tYBzM1e-nvE7rPbjx70VRFx_FEzRu9m36HLN_tue659LNpXW6pCyStikYjKIW'
        . 'I5a0';

    /** Its private scalar, in base64url. */
    private const string SCALAR = 'jpsQnnGQmL-YBIffH1136cspYG6-0iY7X1fCE9-E9LI';

    /** The receiver's key of RFC 8291's section 5, a point that is not the scalar's. */
    private const string OTHER = 'BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkN'
        . 'toIAiw4';

    /** The time 12 hours before the `exp` of RFC 8292's example. */
    private const string NOW = '2016-01-22T16:36:08Z';

    private static function key(): VapidKey
    {
        return VapidKey::fromBase64Url(self::POINT, Secret::named('vapid', self::SCALAR));
    }

    /** What `make` throws, by its kind and the secret it names, or what it answers. */
    private static function why(callable $make): mixed
    {
        try {
            return $make();
        } catch (KeyError $error) {
            return [$error->kind, $error->secretName];
        } catch (VapidError $error) {
            return $error->kind;
        }
    }

    private static function dumped(mixed $value): string
    {
        ob_start();
        var_dump($value);

        return (string) ob_get_clean();
    }

    /** The key on P-256 as SEC1 writes it, its curve named, its point left out where `point` is false. */
    private static function sec1(bool $point): PrivateKey
    {
        $scalar = Base64Url::decoded(self::SCALAR) ?? '';
        $public = Base64Url::decoded(self::POINT) ?? '';
        $body = "\x02\x01\x01\x04\x20{$scalar}\xA0\x0A\x06\x08\x2A\x86\x48\xCE\x3D\x03\x01\x07"
            . ($point ? "\xA1\x44\x03\x42\x00{$public}" : '');

        return PrivateKey::fromSec1(Secret::of("\x30" . \chr(\strlen($body)) . $body));
    }

    public function testTheBoundsAreTheCrates(): void
    {
        $rust = Tables::of('crypto');
        foreach ([
            'VAPID_LIFETIME_SECONDS' => Vapid::LIFETIME,
            'VAPID_MOST_LIFETIME_SECONDS' => Vapid::MOST_LIFETIME,
            'VAPID_MOST_SUBJECT_BYTES' => Vapid::MOST_SUBJECT_BYTES,
            'VAPID_MOST_AUDIENCE_BYTES' => Vapid::MOST_AUDIENCE_BYTES,
        ] as $name => $value) {
            self::assertSame($value, $rust[$name] ?? null, $name);
        }
    }

    public function testAKeyIsReadFromThePairAndFromAKeyThatCarriesItsPoint(): void
    {
        $pair = self::key();
        self::assertSame(self::POINT, $pair->applicationServerKey());
        self::assertSame(KeyKind::EcP256, $pair->private()->kind());
        self::assertSame('vapid', $pair->name());
        self::assertSame(self::POINT, VapidKey::of(self::sec1(true))->applicationServerKey());
        self::assertTrue(VapidKey::of($pair->private())->public()->equals($pair->public()));
        self::assertSame(Base64Url::decoded(self::POINT), $pair->private()->ecPoint());
    }

    public function testAKeyOffP256OrWithoutItsPointIsNoVapidKey(): void
    {
        self::assertSame('unpaired', self::why(static fn(): VapidKey => VapidKey::of(self::sec1(false))));
        self::assertNull(self::sec1(false)->ecPoint());
        $ed25519 = Jwk::readSecret(Secret::of(
            '{"kty":"OKP","crv":"Ed25519","x":"11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo",'
            . '"d":"nWGxne_9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A"}',
        ))->private() ?? throw new RuntimeException('no key');
        self::assertNull($ed25519->ecPoint());
        self::assertSame('curve', self::why(static fn(): VapidKey => VapidKey::of($ed25519)));
        $made = openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_EC, 'curve_name' => 'secp384r1']);
        self::assertNotFalse($made);
        openssl_pkey_export($made, $pem);
        self::assertIsString($pem);
        $p384 = PrivateKey::fromPem(Secret::of($pem));
        self::assertSame('curve', self::why(static fn(): VapidKey => VapidKey::of($p384)));
        self::assertNotNull($p384->ecPoint());
    }

    public function testAPairThatIsNoneIsRefusedNamingTheSecretWhereItIsTheScalar(): void
    {
        $pair = static fn(string $point, string $scalar): mixed => self::why(
            static fn(): VapidKey => VapidKey::fromBase64Url($point, Secret::named('vapid', $scalar)),
        );
        self::assertSame(['encoding', null], $pair(self::POINT . '=', self::SCALAR));
        $short = Base64Url::encoded(substr(Base64Url::decoded(self::POINT) ?? '', 0, -1));
        self::assertSame(['invalid', null], $pair($short, self::SCALAR));
        $compressed = Base64Url::encoded("\x02" . str_repeat("\x01", 32));
        self::assertSame(['unsupported', null], $pair($compressed, self::SCALAR));
        self::assertSame(['encoding', 'vapid'], $pair(self::POINT, self::SCALAR . '!'));
        self::assertSame(['invalid', 'vapid'], $pair(self::POINT, Base64Url::encoded(str_repeat("\x01", 31))));
        self::assertSame(['invalid', 'vapid'], $pair(self::POINT, Base64Url::encoded(str_repeat("\x01", 33))));
        // Halves that differ are held as they are given: the implementation that signs refuses them.
        self::assertSame(
            self::OTHER,
            VapidKey::fromBase64Url(self::OTHER, Secret::of(self::SCALAR))->applicationServerKey(),
        );
    }

    public function testAKeyShowsItsPublicHalfAndNeverItsPrivateOne(): void
    {
        $key = self::key();
        $dumped = self::dumped($key);
        self::assertStringContainsString(self::POINT, $dumped);
        self::assertStringNotContainsString(self::SCALAR, $dumped);
        self::assertStringContainsString('vapid', $dumped);
        self::assertSame(['public' => self::POINT, 'private' => $key->redacted()], $key->__debugInfo());
        self::assertSame($key->private()->redacted(), (string) $key);
        self::assertSame(json_encode($key->redacted()), json_encode($key));
        $this->expectException(LogicException::class);
        serialize($key);
    }

    public function testAContactIsAMailboxOrASite(): void
    {
        $longest = 'mailto:' . str_repeat('a', Vapid::MOST_SUBJECT_BYTES - 7 - 12) . '@example.com';
        self::assertSame(Vapid::MOST_SUBJECT_BYTES, \strlen($longest));
        foreach (['mailto:push@example.com', 'mailto:a@b', 'https://example.com', 'https://example.com/contact?x=1',
            'https://[::1]:8443', $longest] as $text) {
            self::assertSame($text, Subject::of($text)->text, $text);
        }
        foreach (['', 'push@example.com', 'mailto:', 'mailto:@example.com', 'mailto:push@', 'mailto:push',
            'MAILTO:push@example.com', 'http://example.com', 'https://', 'https:///contact',
            'https://user@example.com', 'https://example.com/a b', "mailto:p\u{fc}sh@example.com",
            'mailto:"push"@example.com', "{$longest}m"] as $text) {
            self::assertSame('subject', self::why(static fn(): Subject => Subject::of($text)), $text);
        }
    }

    public function testTheClaimsAreRfc8292sAndLastWithinADay(): void
    {
        $subject = Subject::of('mailto:push@example.com');
        $now = new DateTimeImmutable(self::NOW);
        $claims = Claims::of('https://push.example.net', $subject, $now);
        self::assertSame('https://push.example.net', $claims->audience);
        self::assertSame(1453523768, $claims->expires);
        self::assertSame($subject, $claims->subject);
        self::assertSame(
            '{"aud":"https://push.example.net","exp":1453523768,"sub":"mailto:push@example.com"}',
            $claims->payload(),
        );
        $lasting = static fn(int $lifetime): mixed => self::why(
            static fn(): int => Claims::of('https://push.example.net', $subject, $now, $lifetime)->expires,
        );
        self::assertSame(1453480569, $lasting(1));
        self::assertSame(1453480568 + Vapid::MOST_LIFETIME, $lasting(Vapid::MOST_LIFETIME));
        self::assertSame('lifetime', $lasting(0));
        self::assertSame('lifetime', $lasting(-1));
        self::assertSame('lifetime', $lasting(Vapid::MOST_LIFETIME + 1));
        $within = new DateTimeImmutable('2016-01-22T16:36:08.999Z');
        self::assertSame(1453523768, Claims::of('https://push.example.net', $subject, $within)->expires);
        $before = new DateTimeImmutable('1969-12-31T23:59:59.5Z');
        self::assertSame(-1 + 60, Claims::of('https://push.example.net', $subject, $before, 60)->expires);
    }

    public function testTheAudienceIsAnOrigin(): void
    {
        $subject = Subject::of('mailto:push@example.com');
        $now = new DateTimeImmutable(self::NOW);
        $longest = 'https://' . str_repeat('a', Vapid::MOST_AUDIENCE_BYTES - 16) . '.example';
        self::assertSame(Vapid::MOST_AUDIENCE_BYTES, \strlen($longest));
        foreach (['https://push.example.net', 'https://push.example.net:8443', 'https://[::1]', $longest] as $origin) {
            self::assertSame($origin, Claims::of($origin, $subject, $now)->audience, $origin);
        }
        foreach (['', 'push.example.net', 'http://push.example.net', 'https://', 'https://push.example.net/',
            'https://push.example.net/push/abc', 'https://push.example.net?a', 'https://push.example.net#a',
            'https://user@push.example.net', 'https://push example.net', "{$longest}a"] as $audience) {
            self::assertSame('audience', self::why(
                static fn(): Claims => Claims::of($audience, $subject, $now, 0),
            ), $audience);
        }
    }

    public function testATokenIsSignedWithEs256AndCarriedWithTheKey(): void
    {
        $key = self::key();
        $subject = Subject::of('mailto:push@example.com');
        $claims = Claims::of('https://push.example.net', $subject, new DateTimeImmutable(self::NOW));
        $asked = [];
        $sign = static function (
            Algorithm $algorithm,
            SharedKey|PrivateKey $with,
            string $message,
        ) use (&$asked): string {
            $asked[] = [$algorithm, $with];

            return "signed:{$message}";
        };
        $token = Vapid::token($sign, $key, $claims);
        self::assertSame([[Algorithm::EcdsaP256Sha256, $key->private()]], $asked);
        $read = Compact::read($token->expose());
        self::assertSame('ES256', $read->member('alg'));
        self::assertSame('JWT', $read->member('typ'));
        self::assertSame($claims->payload(), $read->payload());
        [$header] = explode('.', $token->expose());
        self::assertSame(Vapid::HEADER, Base64Url::decoded($header));
        self::assertSame('signed:' . $read->signingInput(), $read->signature());
        self::assertSame(
            "vapid t={$token->expose()}, k=" . self::POINT,
            Vapid::authorization($token, $key)->expose(),
        );
        self::assertStringNotContainsString($token->expose(), (string) Vapid::authorization($token, $key));
    }

    public function testEachRefusalSaysWhy(): void
    {
        // Each says it as the Rust crate's VapidError does.
        foreach ([
            [VapidReason::Curve, 'curve', 'the key is not an EC key on P-256, which ES256 signs with'],
            [
                VapidReason::Unpaired,
                'unpaired',
                'the key carries no public half beside it; give it as a JWK, as the base64url pair, or as PEM '
                    . 'written with its public point',
            ],
            [
                VapidReason::Subject,
                'subject',
                'the contact is not a mailto: address or an https: address of at most 512 bytes',
            ],
            [
                VapidReason::Audience,
                'audience',
                'the push service is not named by an https origin of at most 512 bytes',
            ],
            [VapidReason::Lifetime, 'lifetime', 'a token is good for at least a second and at most 24 hours'],
        ] as [$reason, $kind, $says]) {
            $error = new VapidError($reason);
            self::assertSame($kind, $error->kind);
            self::assertSame($reason, $error->reason);
            self::assertSame($says, $error->getMessage());
        }
    }

    public function testAHostEndsAtItsPathAndHoldsNoLogin(): void
    {
        self::assertSame('push.example.net', Vapid::host('push.example.net/push'));
        self::assertSame('push.example.net', Vapid::host('push.example.net?query'));
        self::assertSame('push.example.net', Vapid::host('push.example.net#fragment'));
        self::assertSame('push.example.net:8443', Vapid::host('push.example.net:8443'));
        self::assertNull(Vapid::host(''));
        self::assertNull(Vapid::host('/push'));
        self::assertNull(Vapid::host('user@push.example.net/push'));
        self::assertTrue(Vapid::unencoded("az-AZ._~:/?#[]@!\$&'()*+,;=%09"));
        self::assertTrue(Vapid::unencoded(''));
        foreach ([' ', '"', '<', '>', '\\', '^', '`', '{', '|', '}', "\u{e9}", "\x7f", "\n"] as $character) {
            self::assertFalse(Vapid::unencoded("a{$character}"), $character);
        }
    }
}
