<?php

declare(strict_types=1);

namespace Lunarlight\WebPush\Tests;

use Lunarlight\Crypto\AgreementPublicKey;
use Lunarlight\Crypto\CryptoError;
use Lunarlight\Crypto\Failure;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Problem\Code;
use Lunarlight\WebPush\Kind;
use Lunarlight\WebPush\WebPushError;
use PHPUnit\Framework\TestCase;

final class WebPushErrorTest extends TestCase
{
    public function testEachKindHasItsNameAndSaysWhatIsWrong(): void
    {
        foreach ([
            [Kind::Endpoint, 'endpoint', '2048 bytes'],
            [Kind::Subscription, 'subscription', '4096 bytes'],
            [Kind::Keys, 'keys', 'p256dh or auth'],
            [Kind::Topic, 'topic', '1 to 32'],
            [Kind::Ttl, 'ttl', '2147483648 seconds'],
            [Kind::TooLong, 'too_long', '3993 bytes'],
            [Kind::Lifetime, 'lifetime', '24 hours'],
            [Kind::Sealing, 'sealing', 'sealed'],
            [Kind::Signing, 'signing', 'signed'],
        ] as [$kind, $name, $says]) {
            $error = new WebPushError($kind);
            self::assertSame($kind, $error->reason);
            self::assertSame($name, $error->kind);
            self::assertStringContainsString($says, $error->getMessage());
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
    }

    public function testEachRefusalSaysWhatHappenedAndWhatToDo(): void
    {
        $code = Code::declare('https://acme.example/errors', 'ACME-1', 422, 'Not pushed', 'Push again.');
        foreach ([
            [new WebPushError(Kind::Endpoint), 'subscribe again'],
            [new WebPushError(Kind::Subscription), 'toJSON()'],
            [new WebPushError(Kind::Keys), 'p256dh and auth'],
            [new WebPushError(Kind::Topic), '1 to 32'],
            [new WebPushError(Kind::Ttl), '2147483648'],
            [new WebPushError(Kind::TooLong), 'less padding'],
            [new WebPushError(Kind::Lifetime), '24 hours'],
            [new WebPushError(Kind::Sealing, crypto: new CryptoError(Failure::Refused)), 'random bytes'],
            [new WebPushError(Kind::Signing, crypto: new CryptoError(Failure::Refused)), 'public half'],
        ] as [$error, $todo]) {
            $problem = $error->explain($code);
            self::assertSame($code, $problem->code);
            self::assertSame('Nothing was sent to the push service.', $problem->means);
            self::assertNotSame('', $problem->what);
            self::assertStringContainsString($todo, $problem->todo);
            self::assertSame($error->getMessage(), $problem->detail);
        }
    }
}
