<?php

declare(strict_types=1);

namespace Lunarlight\WebPush\Tests;

use Lunarlight\Crypto\AgreementPublicKey;
use Lunarlight\Crypto\CryptoError;
use Lunarlight\Crypto\Failure;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Crypto\Reason;
use Lunarlight\Problem\Code;
use Lunarlight\WebPush\Kind;
use Lunarlight\WebPush\WebPushError;
use PHPUnit\Framework\TestCase;

final class WebPushErrorTest extends TestCase
{
    public function testEachKindHasItsNameAndSaysWhatIsWrong(): void
    {
        // Each says it as the Rust crate's Kind does.
        foreach ([
            [
                Kind::Endpoint,
                'endpoint',
                'the endpoint is not an https URL with a host, no login and no fragment, of at most 2048 bytes',
            ],
            [
                Kind::Subscription,
                'subscription',
                'the subscription is not a JSON object of at most 4096 bytes with an endpoint and the keys p256dh '
                    . 'and auth as text',
            ],
            [Kind::Keys, 'keys', "the browser's p256dh or auth cannot be read"],
            [Kind::Topic, 'topic', 'a topic is 1 to 32 letters, digits, - and _'],
            [Kind::Ttl, 'ttl', 'a push service keeps a message for at most 2147483648 seconds'],
            [
                Kind::TooLong,
                'too_long',
                'the payload and its padding are longer than the 3993 bytes a push message holds',
            ],
            [Kind::Lifetime, 'lifetime', 'a VAPID token is good for at least a second and at most 24 hours'],
            [Kind::Sealing, 'sealing', 'the payload could not be sealed for the browser'],
            [Kind::Signing, 'signing', 'the VAPID token could not be signed with the key'],
        ] as [$kind, $name, $says]) {
            $error = new WebPushError($kind);
            self::assertSame($kind, $error->reason);
            self::assertSame($name, $error->kind);
            self::assertSame($says, $error->getMessage());
            self::assertSame($kind->says(), $error->getMessage());
            self::assertNull($error->getPrevious());
            self::assertSame([null, null], [$error->key, $error->crypto]);
        }
        self::assertCount(9, Kind::cases());
    }

    public function testARefusalOfAKeyOrAPortSaysItsOwnReason(): void
    {
        try {
            AgreementPublicKey::of("\x04\x04\x04");
            self::fail('the key was read');
        } catch (KeyError $key) {
            $error = new WebPushError(Kind::Keys, key: $key);
            self::assertSame($key, $error->key);
            self::assertSame(Kind::Keys->says() . ": {$key->getMessage()}", $error->getMessage());
            self::assertSame($key, $error->getPrevious());
        }
        $refused = new CryptoError(Failure::Refused);
        $error = new WebPushError(Kind::Signing, crypto: $refused);
        self::assertSame($refused, $error->crypto);
        self::assertSame(Kind::Signing->says() . ": {$refused->getMessage()}", $error->getMessage());
        self::assertSame($refused, $error->getPrevious());
        // Where both refused, the key is why, as the crate's source says.
        $both = new WebPushError(Kind::Sealing, key: new KeyError(Reason::Encoding), crypto: $refused);
        self::assertSame($both->key, $both->getPrevious());
    }

    public function testEachRefusalSaysWhatHappenedAndWhatToDo(): void
    {
        $code = Code::declare('https://acme.example/errors', 'ACME-1', 422, 'Not pushed', 'Push again.');
        // Each says what to do as the Rust crate's problem does.
        foreach ([
            [
                new WebPushError(Kind::Endpoint),
                "Drop the subscription, and ask the browser to subscribe again: a push service's endpoint is an "
                    . 'https URL with a host and no login.',
            ],
            [
                new WebPushError(Kind::Subscription),
                "Store what the browser's PushSubscription.toJSON() wrote, whole: its endpoint and its keys p256dh "
                    . 'and auth.',
            ],
            [
                new WebPushError(Kind::Keys),
                'Drop the subscription, and ask the browser to subscribe again; store its keys p256dh and auth as '
                    . 'it wrote them, in base64url.',
            ],
            [new WebPushError(Kind::Topic), 'Name the topic with 1 to 32 letters, digits, - and _.'],
            [
                new WebPushError(Kind::Ttl),
                'Ask for a TTL of at most 2147483648 seconds; a push service keeps a message for weeks at most '
                    . 'whatever it is asked.',
            ],
            [
                new WebPushError(Kind::TooLong),
                'Send less in the message, or less padding, and have the service worker fetch the rest when it '
                    . 'arrives.',
            ],
            [
                new WebPushError(Kind::Lifetime),
                'Have each token last at least a second and at most 24 hours; 12 hours is usual.',
            ],
            [
                new WebPushError(Kind::Sealing, crypto: new CryptoError(Failure::Refused)),
                'Drop the subscription if its key is refused, and ask the browser to subscribe again; otherwise send '
                    . 'from a host that has a source of random bytes.',
            ],
            [
                new WebPushError(Kind::Signing, crypto: new CryptoError(Failure::Refused)),
                'Give the key with its own public half, as the Web Push library that made it wrote the pair.',
            ],
        ] as [$error, $todo]) {
            $problem = $error->explain($code);
            self::assertSame($code, $problem->code);
            self::assertSame('Nothing was sent to the push service.', $problem->means);
            self::assertNotSame('', $problem->what);
            self::assertSame($todo, $problem->todo);
            self::assertSame($error->getMessage(), $problem->detail);
        }
    }
}
