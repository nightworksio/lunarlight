<?php

declare(strict_types=1);

namespace Lunarlight\WebPush\Tests;

use Closure;
use DateTimeImmutable;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Crypto\Base64Url;
use Lunarlight\Crypto\Coding;
use Lunarlight\Crypto\Compact;
use Lunarlight\Crypto\CryptoError;
use Lunarlight\Crypto\Curve;
use Lunarlight\Crypto\Failure;
use Lunarlight\Crypto\SharedKey;
use Lunarlight\Crypto\Subject;
use Lunarlight\Crypto\Subscription as Keys;
use Lunarlight\Crypto\Vapid;
use Lunarlight\Crypto\VapidKey;
use Lunarlight\CryptoRustCrypto\Push;
use Lunarlight\Http\Request;
use Lunarlight\Secret\Secret;
use Lunarlight\Tools\Drawn;
use Lunarlight\Tools\Tables;
use Lunarlight\WebPush\Kind;
use Lunarlight\WebPush\Message;
use Lunarlight\WebPush\Sender;
use Lunarlight\WebPush\Subscription;
use Lunarlight\WebPush\Topic;
use Lunarlight\WebPush\Urgency;
use Lunarlight\WebPush\WebPushError;
use PHPUnit\Framework\TestCase;
use ReflectionMethod;
use RuntimeException;

final class SenderTest extends TestCase
{
    private const string ENDPOINT = 'https://push.example.net/push/JzLQ3raZJfFBR0aqvOMsLrt54w4rJUsV';

    /** RFC 8291's section 5: the receiver's key and secret, the message, what was drawn, and the body. */
    private const string P256DH
        = 'BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4';

    private const string AUTH = 'BTBZMqHH6r4Tts7J_aSIgg';

    private const string PLAIN = 'When I grow up, I want to be a watermelon';

    private const string DRAWN = 'yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRwMa_qtrWeViAMJLUVGdvOX';

    private const string BODY = 'DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6'
        . 'e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPTpK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSx'
        . 'sj_Qulcy4a-fN';

    /** RFC 7515 A.3's key, as the pair of base64url texts. */
    private const string POINT
        = 'BH_Nzidw9sRdQYPL7m_bS3tYBzM1e-nvE7rPbjx70VRFx_FEzRu9m36HLN_tue659LNpXW6pCyStikYjKIWI5a0';

    private const string SCALAR = 'jpsQnnGQmL-YBIffH1136cspYG6-0iY7X1fCE9-E9LI';

    /** RFC 8292's time less 12 hours. */
    private const int NOW = 1_453_480_568;

    private static function subscription(string $endpoint = self::ENDPOINT): Subscription
    {
        return Subscription::fromBase64Url($endpoint, self::P256DH, Secret::of(self::AUTH));
    }

    /**
     * @param ?Closure(mixed, mixed, string): string $sign
     * @param ?Closure(Keys, string, int): string $seal
     */
    private static function sender(?Closure $sign = null, ?Closure $seal = null): Sender
    {
        return new Sender(
            new StoppedClock(new DateTimeImmutable('@' . self::NOW)),
            VapidKey::fromBase64Url(self::POINT, Secret::named('vapid', self::SCALAR)),
            Subject::of('mailto:push@example.com'),
            sign: $sign,
            seal: $seal,
        );
    }

    /** The sender that seals as RFC 8291 drew, and signs as the package does. */
    private static function rfc8291(): Sender
    {
        $drawn = Drawn::of(Base64Url::decoded(self::DRAWN) ?? '');

        return self::sender(seal: static fn(Keys $to, string $plain, int $padding): string => Push::sealedPush(
            $to,
            $plain,
            $padding,
            $drawn,
        ));
    }

    /** @return list<string> */
    private static function names(Request $request): array
    {
        return array_map(static fn(array $header): string => $header[0], $request->headers);
    }

    private static function refused(Closure $write): WebPushError
    {
        try {
            $write();
        } catch (WebPushError $error) {
            return $error;
        }
        self::fail('it was written');
    }

    public function testTheBoundsAreTheCrates(): void
    {
        self::assertSame(Sender::MOST_ANSWER_BYTES, Tables::of('webpush')['MOST_ANSWER_BYTES'] ?? null);
    }

    public function testTheMessageOfRfc8291IsPushedWhole(): void
    {
        $request = self::rfc8291()->request(self::subscription(), Message::of(self::PLAIN, 10));
        self::assertSame('POST', $request->method);
        self::assertSame(self::ENDPOINT, $request->url->expose());
        self::assertSame(
            ['TTL', 'Urgency', 'Content-Encoding', 'Content-Type', 'Authorization'],
            self::names($request),
        );
        self::assertSame('10', $request->header('TTL')?->expose());
        self::assertSame('normal', $request->header('Urgency')?->expose());
        self::assertSame('aes128gcm', $request->header('Content-Encoding')?->expose());
        self::assertSame('application/octet-stream', $request->header('Content-Type')?->expose());
        self::assertSame(Base64Url::decoded(self::BODY), $request->exposedBody());
        self::assertSame(Sender::MOST_ANSWER_BYTES, $request->mostBytes);
        self::assertFalse($request->repeats());
    }

    public function testTheAuthorizationNamesThePushServiceAndHoldsByTheKey(): void
    {
        $sender = self::rfc8291();
        $request = $sender->request(self::subscription(), Message::of(self::PLAIN, 10));
        $authorization = $request->header('Authorization')?->expose() ?? '';
        self::assertSame(1, preg_match('/\Avapid t=([^,]+), k=(.+)\z/', $authorization, $parts));
        self::assertSame(self::POINT, $parts[2]);
        $read = Compact::read($parts[1]);
        self::assertSame(
            '{"aud":"https://push.example.net","exp":1453523768,"sub":"mailto:push@example.com"}',
            $read->payload(),
        );
        $der = Curve::P256->signatureToDer($read->signature()) ?? '';
        self::assertSame(1, openssl_verify($read->signingInput(), $der, $sender->key()->public()->toPem(), 'sha256'));
        self::assertStringNotContainsString($parts[1], print_r($request, true));
    }

    public function testATopicAndAnUrgencyAreNamed(): void
    {
        $message = Message::of(self::PLAIN, 600)->withUrgency(Urgency::High)->withTopic(Topic::of('upd'));
        $request = self::rfc8291()->request(self::subscription(), $message);
        self::assertSame(
            ['TTL', 'Urgency', 'Topic', 'Content-Encoding', 'Content-Type', 'Authorization'],
            self::names($request),
        );
        self::assertSame('600', $request->header('TTL')?->expose());
        self::assertSame('high', $request->header('Urgency')?->expose());
        self::assertSame('upd', $request->header('Topic')?->expose());
    }

    public function testAWakeCarriesNoBodyAndSaysNoCoding(): void
    {
        $sealed = false;
        $sender = self::sender(seal: static function () use (&$sealed): string {
            $sealed = true;

            return '';
        });
        $request = $sender->request(self::subscription(), Message::wake(43_200)->padded(PHP_INT_MAX));
        self::assertSame(['TTL', 'Urgency', 'Authorization'], self::names($request));
        self::assertNull($request->exposedBody());
        self::assertFalse($sealed);
    }

    public function testWhatTheCallerAsksIsCheckedBeforeAnythingIsSealedOrSigned(): void
    {
        $sender = self::sender(seal: static fn(): string => throw new CryptoError(Failure::Unsealable));
        $to = self::subscription();
        $refused = static fn(Message $message): Kind => self::refused(
            static fn(): Request => $sender->request($to, $message),
        )->reason;
        $day = 86_400;
        self::assertSame(Kind::Ttl, $refused(Message::wake(Message::MOST_TTL + 1)));
        self::assertSame(Kind::Ttl, $refused(Message::wake(-1)));
        $longest = str_repeat("\0", Coding::MOST_PUSH_BYTES);
        self::assertSame(Kind::TooLong, $refused(Message::of($longest . "\0", $day)));
        self::assertSame(Kind::TooLong, $refused(Message::of(substr($longest, 1), $day)->padded(2)));
        self::assertSame(Kind::TooLong, $refused(Message::of('a', $day)->padded(PHP_INT_MAX)));
        self::assertSame(Kind::TooLong, $refused(Message::of('a', $day)->padded(-1)));
        // Only the sealer refuses what is left.
        self::assertSame(Kind::Sealing, $refused(Message::of($longest, $day)));
        self::assertSame(Kind::Sealing, $refused(Message::of(substr($longest, 1), Message::MOST_TTL)->padded(1)));
        self::assertSame(Kind::Sealing, $refused(Message::of('a', 0)));
    }

    public function testATokenLastsFromASecondToADay(): void
    {
        $lasting = static function (int $seconds): ?Kind {
            try {
                self::sender()->lasting($seconds)->request(self::subscription(), Message::wake(60));

                return null;
            } catch (WebPushError $error) {
                return $error->reason;
            }
        };
        self::assertNull($lasting(1));
        self::assertNull($lasting(Vapid::MOST_LIFETIME));
        self::assertSame(Kind::Lifetime, $lasting(0));
        self::assertSame(Kind::Lifetime, $lasting(Vapid::MOST_LIFETIME + 1));
    }

    public function testATokenIsCountedFromTheClockAndLastsAsItIsAsked(): void
    {
        $request = self::sender()->lasting(60)->request(self::subscription(), Message::wake(1));
        $authorization = $request->header('Authorization')?->expose() ?? '';
        preg_match('/\Avapid t=([^,]+),/', $authorization, $parts);
        self::assertStringContainsString('"exp":' . (self::NOW + 60) . ',', Compact::read($parts[1] ?? '')->payload());
    }

    public function testAnOriginLongerThanATokenNamesIsNoEndpoint(): void
    {
        $to = self::subscription('https://' . str_repeat('a', 600) . '.example/push');
        self::assertSame(
            Kind::Endpoint,
            self::refused(static fn(): Request => self::sender()->request($to, Message::wake(1)))->reason,
        );
    }

    public function testAPortThatRefusesIsNamedWithItsReason(): void
    {
        $refusal = new CryptoError(Failure::Refused);
        $to = self::subscription();
        $sealing = self::refused(static fn(): Request => self::sender(
            seal: static fn(): string => throw $refusal,
        )->request($to, Message::of(self::PLAIN, 1)));
        self::assertSame([Kind::Sealing, $refusal], [$sealing->reason, $sealing->crypto]);
        $signing = self::refused(static fn(): Request => self::sender(
            sign: static fn(): string => throw $refusal,
        )->request($to, Message::of(self::PLAIN, 1)));
        self::assertSame([Kind::Signing, $refusal], [$signing->reason, $signing->crypto]);
    }

    public function testAKeyWhoseHalvesDifferIsRefusedWhenItSigns(): void
    {
        $other = 'BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4';
        $sender = new Sender(
            new StoppedClock(new DateTimeImmutable('@' . self::NOW)),
            VapidKey::fromBase64Url($other, Secret::named('vapid', self::SCALAR)),
            Subject::of('mailto:push@example.com'),
        );
        $to = self::subscription();
        $error = self::refused(static fn(): Request => $sender->request($to, Message::wake(1)));
        self::assertSame(Kind::Signing, $error->reason);
        self::assertSame('vapid', $error->crypto?->secretName);
    }

    public function testOnlyAPrivateKeyIsSignedWith(): void
    {
        $signed = new ReflectionMethod(Sender::class, 'signed');
        $this->expectExceptionObject(new CryptoError(Failure::Refused, 'shared'));
        $signed->invoke(
            null,
            \Lunarlight\Crypto\Algorithm::EcdsaP256Sha256,
            SharedKey::of(Secret::named('shared', str_repeat('k', 32))),
            'message',
        );
    }

    public function testASenderShowsItsKeysPublicHalfAndNeverItsPrivateOne(): void
    {
        $sender = self::rfc8291();
        self::assertSame(self::POINT, $sender->key()->applicationServerKey());
        self::assertSame(
            ['key' => $sender->key(), 'contact' => 'mailto:push@example.com', 'lifetime' => Vapid::LIFETIME],
            $sender->__debugInfo(),
        );
        $shown = print_r($sender, true);
        self::assertStringContainsString(self::POINT, $shown);
        self::assertStringContainsString('mailto:push@example.com', $shown);
        self::assertStringNotContainsString(self::SCALAR, $shown);
        self::assertStringNotContainsString(self::SCALAR, var_export($sender, true));
    }

    public function testAFailingSourceOfBytesIsRefusedAsSealing(): void
    {
        $sender = self::sender(seal: static fn(Keys $to, string $plain, int $padding): string => Push::sealedPush(
            $to,
            $plain,
            $padding,
            static fn(): string => throw new RuntimeException('no bytes'),
        ));
        $to = self::subscription();
        self::assertSame(
            Kind::Sealing,
            self::refused(static fn(): Request => $sender->request($to, Message::of('a', 1)))->reason,
        );
    }
}
