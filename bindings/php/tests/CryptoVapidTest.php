<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use Error;
use Exception;
use Lunarlight\Crypto\Compact;
use Lunarlight\Crypto\KeyKind;
use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Crypto\Subject;
use Lunarlight\Crypto\Vapid;
use Lunarlight\Crypto\VapidClaims;
use Lunarlight\Crypto\VapidError;
use Lunarlight\Crypto\VapidKey;
use Lunarlight\Crypto\VapidReason;
use Lunarlight\Problem\Code;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Decoded;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use ReflectionMethod;
use RuntimeException;
use Throwable;
use ValueError;

/**
 * VAPID's classes of `Lunarlight\Crypto\` beyond what the vectors ask: the bounds of a token held to
 * `tables.json`, a key that shows its public half and its private half's redaction alone, claims read
 * back, each refusal explained as the crate explains it, and only the extension makes an object of
 * any of them.
 */
final class CryptoVapidTest extends TestCase
{
    public function testTheBoundsOfATokenAreTheCratesTables(): void
    {
        $tables = Tables::of('crypto');

        self::assertSame(
            [
                $tables['VAPID_LIFETIME_SECONDS'],
                $tables['VAPID_MOST_LIFETIME_SECONDS'],
                $tables['VAPID_MOST_SUBJECT_BYTES'],
                $tables['VAPID_MOST_AUDIENCE_BYTES'],
            ],
            [Vapid::LIFETIME, Vapid::MOST_LIFETIME, Vapid::MOST_SUBJECT_BYTES, Vapid::MOST_AUDIENCE_BYTES],
        );
    }

    public function testATokenIsSignedForItsClaimsUnderTheHeaderEveryTokenHas(): void
    {
        $drawn = PrivateKey::drawn(KeyKind::EcP256);
        $key = VapidKey::of($drawn);
        $now = new DateTimeImmutable('@1453480568');
        $claims = VapidClaims::of('https://push.example.net', Subject::of('mailto:push@example.com'), $now);

        self::assertSame(
            ['https://push.example.net', 1453480568 + Vapid::LIFETIME, 'mailto:push@example.com'],
            [$claims->audience(), $claims->expires(), $claims->subject()->text()],
        );
        self::assertGreaterThan(time(), VapidClaims::of('https://push.example.net', $claims->subject())->expires());
        $read = Compact::read(Vapid::token($key, $claims)->expose());
        [$header] = explode('.', $read->signingInput());
        self::assertSame(Vapid::HEADER, Decoded::base64url($header));
        self::assertSame($drawn->exposePkcs8(), $key->private()->exposePkcs8());
        self::assertSame(
            ['public' => $key->applicationServerKey(), 'private' => '[REDACTED]'],
            $key->__debugInfo(),
        );
    }

    public function testWhatIsRefusedSaysWhyAndExplainsItselfAsTheCrateDoes(): void
    {
        $code = Code::declare('ACME_E0038', 400, 'No token', 'Ask again.', 'https://acme.example/errors');
        $subject = Subject::of('https://example.com');
        $refusals = [
            'curve' => static fn(): mixed => VapidKey::of(PrivateKey::drawn(KeyKind::Ed25519)),
            'subject' => static fn(): mixed => Subject::of('push@example.com'),
            'audience' => static fn(): mixed => VapidClaims::of('https://push.example.net/', $subject),
            'lifetime' => static fn(): mixed => VapidClaims::of('https://push.example.net', $subject, null, -1),
        ];
        foreach ($refusals as $kind => $refusal) {
            $refused = self::thrown($refusal);
            self::assertInstanceOf(VapidError::class, $refused, $kind);
            self::assertSame([VapidReason::from($kind), VapidReason::from($kind), $kind], [
                $refused->reason,
                $refused->reason(),
                $refused->kind(),
            ]);
            self::assertSame($refused->getMessage(), $refused->explain($code)->detail());
        }

        $key = VapidKey::of(PrivateKey::drawn(KeyKind::EcP256));
        $token = self::thrown(static fn(): mixed => Vapid::authorization(new Secret("\xFF"), $key));
        self::assertInstanceOf(ValueError::class, $token);
    }

    public function testNoKeyIsSerialisedAndOnlyTheExtensionMakesOne(): void
    {
        $key = VapidKey::of(PrivateKey::drawn(KeyKind::EcP256));
        $subject = Subject::of('mailto:push@example.com');
        $objects = [
            VapidKey::class => $key,
            Subject::class => $subject,
            VapidClaims::class => VapidClaims::of('https://push.example.net', $subject),
            Vapid::class => null,
            VapidError::class => self::thrown(static fn(): mixed => Subject::of('')),
        ];
        $scope = self::class;
        foreach ($objects as $class => $object) {
            $reflected = new ReflectionClass($class);
            self::assertTrue($reflected->isFinal(), $class);
            self::assertSame($object instanceof Throwable, $reflected->hasMethod('__toString'), $class);
            self::assertSame("Call to private {$class}::__construct() from scope {$scope}", self::made($class));
            if ($object === null) {
                continue;
            }
            try {
                serialize($object);
                self::fail("{$class} was serialised");
            } catch (Exception $refused) {
                self::assertSame("Serialization of '{$class}' is not allowed", $refused->getMessage());
            }
            $constructor = new ReflectionMethod($class, '__construct');
            $refused = self::thrown(static fn(): mixed => $constructor->invoke($object));
            self::assertSame(
                [Error::class, 'the object is not made: only the extension makes one'],
                [$refused::class, $refused->getMessage()],
                $class,
            );
        }
    }

    /** What making an object of `class` from outside the extension throws, by its message. */
    private static function made(string $class): string
    {
        try {
            new $class();
        } catch (Error $refused) {
            return $refused->getMessage();
        }

        return 'made';
    }

    /** @param Closure(): mixed $call */
    private static function thrown(Closure $call): Throwable
    {
        try {
            $call();
        } catch (Throwable $thrown) {
            return $thrown;
        }

        throw new RuntimeException('it was not refused');
    }
}
