<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Error;
use Lunarlight\Crypto\Subject;
use Lunarlight\Crypto\VapidKey;
use Lunarlight\Http\Headers;
use Lunarlight\Http\Response;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\WebPush;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionMethod;

/**
 * Nothing a class of `Lunarlight\WebPush\` holds can be printed (AGENTS.md rule 3), as
 * NothingPrintsTest holds every other class the extension registers: each made holding an
 * endpoint, a browser's secret, a payload or a private key, printed every way PHP prints an object
 * and refused by `serialize`.
 */
final class WebPushPrintsNothingTest extends TestCase
{
    /** The part of RFC 8291's endpoint past its origin, which lets anyone push to its browser. */
    private const string PATH = 'JzLQ3raZJfFBR0aqvOMsLrt54w4rJUsV';

    private const string ENDPOINT = 'https://push.example.net/push/' . self::PATH;

    /** RFC 8291's browser key and its secret. */
    private const string P256DH
        = 'BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4';

    private const string AUTH = 'BTBZMqHH6r4Tts7J_aSIgg';

    /** RFC 8292's application server key, and the private half no object may show. */
    private const string PUBLIC
        = 'BH_Nzidw9sRdQYPL7m_bS3tYBzM1e-nvE7rPbjx70VRFx_FEzRu9m36HLN_tue659LNpXW6pCyStikYjKIWI5a0';

    private const string PRIVATE = 'jpsQnnGQmL-YBIffH1136cspYG6-0iY7X1fCE9-E9LI';

    /** A payload, made up, which no object may show. */
    private const string PAYLOAD = 'meet me under the watermelon tree';

    /** The classes only the extension makes. */
    private const array MADE_BY_IT = [
        WebPush\Endpoint::class, WebPush\Topic::class, WebPush\Message::class, WebPush\Answer::class,
    ];

    /**
     * Every class of webpush the extension registers, as {@see NothingPrintsTest::made()} lists
     * those of the other components.
     *
     * @return array<class-string, non-empty-list<(Closure(): object)|string>>
     */
    public static function made(): array
    {
        $subscription = static fn(): WebPush\Subscription => WebPush\Subscription::fromBase64url(
            self::ENDPOINT,
            self::P256DH,
            new Secret(self::AUTH, 'auth'),
        );
        $key = static fn(): VapidKey => VapidKey::fromBase64url(self::PUBLIC, new Secret(self::PRIVATE, 'vapid'));
        $sender = static fn(): WebPush\Sender => new WebPush\Sender($key(), Subject::of('mailto:push@example.com'));
        $headers = Headers::received([['Retry-After', '2']]);

        return [
            WebPush\WebPushError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => WebPush\Subscription::fromBase64url(
                        self::ENDPOINT,
                        'BCVxsr7N',
                        new Secret(self::AUTH, 'auth'),
                    ),
                ),
                self::PATH,
                self::AUTH,
            ],
            WebPush\Endpoint::class => [static fn(): object => WebPush\Endpoint::of(self::ENDPOINT), self::PATH],
            WebPush\Subscription::class => [$subscription, self::PATH, self::AUTH],
            WebPush\Topic::class => [static fn(): object => WebPush\Topic::of('fruit'), self::PAYLOAD],
            WebPush\Message::class => [
                static fn(): object => WebPush\Message::of(self::PAYLOAD, 60)->padded(16),
                self::PAYLOAD,
            ],
            WebPush\Sender::class => [$sender, self::PRIVATE],
            WebPush\Answer::class => [
                static fn(): object => WebPush\Answer::read(new Response(429, $headers)),
                self::PRIVATE,
            ],
        ];
    }

    /** @param Closure(): object $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(Closure $made, string ...$held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, ...$held);
    }

    /** An endpoint, a subscription or a payload written into a text by mistake fails there. */
    public function testWhatIsHeldHasNoString(): void
    {
        foreach ([WebPush\Endpoint::class, WebPush\Subscription::class, WebPush\Message::class] as $class) {
            self::assertFalse(method_exists($class, '__toString'), $class);
        }
    }

    public function testOnlyTheExtensionMakesWhatItHandsOut(): void
    {
        foreach (self::MADE_BY_IT as $class) {
            $made = self::made()[$class][0];
            self::assertInstanceOf(Closure::class, $made);
            $constructor = new ReflectionMethod($class, '__construct');
            self::assertTrue($constructor->isPrivate(), $class);
            $refused = Printing::thrown(static fn(): mixed => $constructor->invoke($made()));
            self::assertSame(
                [Error::class, 'the object is not made: only the extension makes one'],
                [$refused::class, $refused->getMessage()],
                $class,
            );
        }
    }
}
