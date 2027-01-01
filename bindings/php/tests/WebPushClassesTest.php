<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use InvalidArgumentException;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Crypto\AgreementPublicKey;
use Lunarlight\Crypto\AuthSecret;
use Lunarlight\Crypto\Failure;
use Lunarlight\Crypto\Reason as KeyReason;
use Lunarlight\Crypto\Subject;
use Lunarlight\Crypto\Subscription as Keys;
use Lunarlight\Crypto\Vapid;
use Lunarlight\Crypto\VapidKey;
use Lunarlight\Http\Headers;
use Lunarlight\Http\Method;
use Lunarlight\Http\Response;
use Lunarlight\Problem\Code;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Handed;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Tests\Support\Said;
use Lunarlight\Tests\Support\Tables;
use Lunarlight\WebPush\Answer;
use Lunarlight\WebPush\AnswerKind;
use Lunarlight\WebPush\Endpoint;
use Lunarlight\WebPush\Message;
use Lunarlight\WebPush\PushService;
use Lunarlight\WebPush\Reason;
use Lunarlight\WebPush\Sender;
use Lunarlight\WebPush\Subscription;
use Lunarlight\WebPush\Topic;
use Lunarlight\WebPush\Urgency;
use Lunarlight\WebPush\WebPushError;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Random\Randomizer;
use TypeError;

/**
 * The extension's webpush classes beyond what the vectors ask: the constants, each value a message
 * and a sender hold, a subscription made of its keys, what a refusal says of why, and what is no
 * argument at all.
 */
final class WebPushClassesTest extends TestCase
{
    /** RFC 8291's browser, section 5: its endpoint, its public key and its secret. */
    private const string ENDPOINT = 'https://push.example.net/push/JzLQ3raZJfFBR0aqvOMsLrt54w4rJUsV';

    private const string P256DH
        = 'BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4';

    private const string AUTH = 'BTBZMqHH6r4Tts7J_aSIgg';

    /** RFC 8292's application server, section 3.2: its public key and its private one. */
    private const string PUBLIC
        = 'BH_Nzidw9sRdQYPL7m_bS3tYBzM1e-nvE7rPbjx70VRFx_FEzRu9m36HLN_tue659LNpXW6pCyStikYjKIWI5a0';

    private const string PRIVATE = 'jpsQnnGQmL-YBIffH1136cspYG6-0iY7X1fCE9-E9LI';

    public function testTheConstantsAreTheCrates(): void
    {
        $crate = Tables::of('webpush');
        self::assertSame(
            [
                $crate['MOST_ANSWER_BYTES'], $crate['MOST_ENDPOINT_BYTES'], $crate['MOST_SUBSCRIPTION_BYTES'],
                $crate['MOST_TOPIC_CHARS'], $crate['MOST_TTL'],
            ],
            [
                Sender::MOST_ANSWER_BYTES, Endpoint::MOST_BYTES, Subscription::MOST_BYTES, Topic::MOST_CHARS,
                Message::MOST_TTL,
            ],
        );
        self::assertSame(
            [
                'endpoint', 'service', 'subscription', 'keys', 'topic', 'ttl', 'too_long', 'lifetime', 'sealing',
                'signing',
            ],
            array_column(Reason::cases(), 'value'),
        );
        self::assertSame(['very-low', 'low', 'normal', 'high'], array_column(Urgency::cases(), 'value'));
        self::assertSame(
            ['created', 'gone', 'too_large', 'rate_limited', 'unauthorized', 'other'],
            array_column(AnswerKind::cases(), 'value'),
        );
        self::assertIsArray($crate['PUSH_SERVICES']);
        $services = array_column(PushService::cases(), 'value');
        sort($services);
        self::assertSame(array_keys($crate['PUSH_SERVICES']), $services);
    }

    public function testAnEndpointNamesItsServiceAndHandsItselfOverByExposeAlone(): void
    {
        $endpoint = Endpoint::of('https://Push.Example.net:8443/push/abc');
        self::assertSame(
            ['https://push.example.net:8443', 'push.example.net', 'https://Push.Example.net:8443/push/abc'],
            [$endpoint->origin, $endpoint->host, $endpoint->expose()],
        );
        self::assertSame('tidings', Topic::of('tidings')->text);
    }

    public function testASubscriptionIsMadeOfItsEndpointAndItsKeysAndHandsBothBack(): void
    {
        $keys = new Keys(
            AgreementPublicKey::fromBase64url(self::P256DH),
            AuthSecret::fromBase64url(new Secret(self::AUTH)),
        );
        $made = new Subscription(Endpoint::of(self::ENDPOINT), $keys);
        $read = Subscription::fromBase64url(self::ENDPOINT, self::P256DH, new Secret(self::AUTH, 'auth'));
        foreach ([$made, $read] as $subscription) {
            self::assertSame(
                [self::ENDPOINT, self::P256DH, Keys::class],
                [
                    $subscription->endpoint()->expose(),
                    $subscription->keys()->public->base64url(),
                    $subscription->keys()::class,
                ],
            );
        }
    }

    public function testAMessageHoldsWhatItIsAskedAndEachSettingIsANewOne(): void
    {
        $plain = Message::of('a watermelon', 60);
        self::assertSame(
            ['a watermelon', 60, Urgency::Normal, null, 0],
            [$plain->payload(), $plain->ttl, $plain->urgency, $plain->topic, $plain->padding],
        );
        $set = $plain->withUrgency(Urgency::High)->withTopic(Topic::of('fruit'))->padded(16);
        self::assertSame(
            ['a watermelon', 60, Urgency::High, 'fruit', 16],
            [$set->payload(), $set->ttl, $set->urgency, $set->topic?->text, $set->padding],
        );
        self::assertSame([Urgency::Normal, null, 0], [$plain->urgency, $plain->topic, $plain->padding]);
        $wake = Message::wake(30);
        self::assertSame([null, 30], [$wake->payload(), $wake->ttl]);
    }

    public function testASenderHoldsItsKeyAndHowLongItsTokensLast(): void
    {
        $key = self::key();
        $sender = new Sender($key, Subject::of('mailto:push@example.com'));
        $lasting = $sender->lasting(600);
        self::assertSame(
            [Vapid::LIFETIME, 600, 0, self::PUBLIC],
            [
                $sender->lifetime,
                $lasting->lifetime,
                $sender->lasting(-1)->lifetime,
                $sender->key()->applicationServerKey(),
            ],
        );
    }

    public function testAPushIsWrittenAtTheTimeTheClockTellsAndReadsItsAnswerWithin(): void
    {
        $sender = new Sender(self::key(), Subject::of('mailto:push@example.com'));
        $clock = new StoppedClock(new DateTimeImmutable('2016-01-22T16:36:08Z'));
        $message = Message::wake(60)->withTopic(Topic::of('fruit'));
        $request = $sender->request(self::subscription(), $message, null, $clock);
        self::assertSame(
            [Method::Post, Sender::MOST_ANSWER_BYTES, self::ENDPOINT, '', 'fruit'],
            [
                $request->method,
                $request->most,
                $request->url()->expose(),
                $request->payload()->expose(),
                $request->headers()->get('Topic')?->expose(),
            ],
        );
        $sealed = $sender->request(self::subscription(), Message::of('a watermelon', 60));
        self::assertSame('aes128gcm', $sealed->headers()->get('Content-Encoding')?->expose());
        self::assertGreaterThan(\strlen('a watermelon'), \strlen($sealed->payload()->expose()));
    }

    /** @return array<string, array{int, ?array{string, string}, AnswerKind, ?int, bool}> */
    public static function answers(): array
    {
        return [
            'created' => [201, null, AnswerKind::Created, null, false],
            'gone' => [410, null, AnswerKind::Gone, null, true],
            'not found' => [404, null, AnswerKind::Gone, null, true],
            'too large' => [413, null, AnswerKind::TooLarge, null, false],
            'rate limited' => [429, ['Retry-After', '2'], AnswerKind::RateLimited, 2000, false],
            'unauthorized' => [403, null, AnswerKind::Unauthorized, null, false],
            'other' => [503, ['Retry-After', '1.5'], AnswerKind::Other, 1500, false],
        ];
    }

    /** @param ?array{string, string} $header */
    #[DataProvider('answers')]
    public function testAnAnswerSaysWhatBecameOfThePush(
        int $status,
        ?array $header,
        AnswerKind $kind,
        ?int $wait,
        bool $gone,
    ): void {
        $headers = Headers::received($header === null ? [] : [$header]);
        $answer = Answer::read(new Response($status, $headers));
        self::assertSame(
            [$kind, $status, $wait, $gone],
            [$answer->kind, $answer->status, $answer->retryAfter, $answer->isGone()],
        );
    }

    /** @return array<string, array{Closure(): mixed, Reason, ?KeyReason, ?Failure}> */
    public static function refused(): array
    {
        $sender = static fn(): Sender => new Sender(self::key(), Subject::of('mailto:push@example.com'));
        $to = self::subscription(...);
        $dry = static fn(): Randomizer => new Randomizer(new Handed(''));

        return [
            'an endpoint that is no URL' => [static fn(): mixed => Endpoint::of('push'), Reason::Endpoint, null, null],
            'a subscription that is no object' => [
                static fn(): mixed => Subscription::fromJson('[]'), Reason::Subscription, null, null,
            ],
            'a p256dh cut short' => [
                static fn(): mixed => Subscription::fromBase64url(self::ENDPOINT, 'BCVxsr7N', new Secret(self::AUTH)),
                Reason::Keys,
                KeyReason::Invalid,
                null,
            ],
            'a topic past its alphabet' => [static fn(): mixed => Topic::of('a topic'), Reason::Topic, null, null],
            'a time to keep it below zero' => [
                static fn(): mixed => $sender()->request($to(), Message::wake(-1)), Reason::Ttl, null, null,
            ],
            'a time to keep it past the most' => [
                static fn(): mixed => $sender()->request($to(), Message::wake(Message::MOST_TTL + 1)),
                Reason::Ttl,
                null,
                null,
            ],
            'padding below zero' => [
                static fn(): mixed => $sender()->request($to(), Message::of('a', 60)->padded(-1)),
                Reason::TooLong,
                null,
                null,
            ],
            'a token lasting less than none' => [
                static fn(): mixed => $sender()->lasting(-1)->request($to(), Message::wake(60)),
                Reason::Lifetime,
                null,
                null,
            ],
            'a token lasting past a day' => [
                static fn(): mixed => $sender()->lasting(Vapid::MOST_LIFETIME + 1)->request($to(), Message::wake(60)),
                Reason::Lifetime,
                null,
                null,
            ],
            'a payload sealed with nothing drawn' => [
                static fn(): mixed => $sender()->request($to(), Message::of('a', 60), $dry()),
                Reason::Sealing,
                null,
                Failure::Unsealable,
            ],
            'a key whose halves differ' => [
                static fn(): mixed => new Sender(
                    VapidKey::fromBase64url(self::P256DH, new Secret(self::PRIVATE)),
                    Subject::of('mailto:push@example.com'),
                )->request($to(), Message::wake(60)),
                Reason::Signing,
                null,
                Failure::Refused,
            ],
        ];
    }

    #[DataProvider('refused')]
    public function testWhatIsRefusedSaysWhy(Closure $call, Reason $reason, ?KeyReason $key, ?Failure $failure): void
    {
        $refused = Printing::thrown($call);
        self::assertInstanceOf(WebPushError::class, $refused);
        self::assertSame(InvalidArgumentException::class, get_parent_class($refused));
        self::assertSame(
            [$reason, $reason, $reason->value, $key, $failure],
            [$refused->reason, $refused->reason(), $refused->kind(), $refused->keyReason, $refused->failure],
        );
        $drawn = $failure === Failure::Unsealable ? 'no bytes are left to draw' : null;
        self::assertSame($drawn, $refused->getPrevious()?->getMessage());
        self::assertContains('webpush.kind.' . $reason->value, Said::ids($refused->said()));
        $code = Code::declare('ACME-1', 422, 'Not pushed', 'Push again.', 'https://acme.example/errors');
        self::assertSame($refused->getMessage(), $refused->explain($code)->detail());
    }

    /** @return array<string, array{Closure(): mixed, string}> */
    public static function wrong(): array
    {
        $sender = static fn(): Sender => new Sender(self::key(), Subject::of('mailto:push@example.com'));

        return [
            'a randomizer that is none' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => $sender()->request(self::subscription(), Message::wake(60), 'random'),
                'a Random\Randomizer was expected',
            ],
            'a clock that is none' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => $sender()->request(self::subscription(), Message::wake(60), null, 'now'),
                'a Lunarlight\Clock\Clock or a Psr\Clock\ClockInterface was expected',
            ],
        ];
    }

    #[DataProvider('wrong')]
    public function testWhatIsNoArgumentIsRefused(Closure $call, string $said): void
    {
        $refused = Printing::thrown($call);
        self::assertSame([TypeError::class, $said], [$refused::class, $refused->getMessage()]);
    }

    /** RFC 8292's application server key. */
    private static function key(): VapidKey
    {
        return VapidKey::fromBase64url(self::PUBLIC, new Secret(self::PRIVATE, 'vapid'));
    }

    /** RFC 8291's browser. */
    private static function subscription(): Subscription
    {
        return Subscription::fromBase64url(self::ENDPOINT, self::P256DH, new Secret(self::AUTH, 'auth'));
    }
}
