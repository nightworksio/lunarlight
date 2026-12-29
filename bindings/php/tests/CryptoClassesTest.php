<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use ArgumentCountError;
use Closure;
use Error;
use Exception;
use InvalidArgumentException;
use Lunarlight\Crypto\Bucket;
use Lunarlight\Crypto\Digest;
use Lunarlight\Crypto\Encoding;
use Lunarlight\Crypto\Framing;
use Lunarlight\Crypto\Hash;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Crypto\Parts;
use Lunarlight\Crypto\Reason;
use Lunarlight\Crypto\SharedKey;
use Lunarlight\Problem\Code;
use Lunarlight\Problem\Explain;
use Lunarlight\Secret\Secret;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use ReflectionMethod;
use RuntimeException;
use Throwable;
use ValueError;

/**
 * The classes of `Lunarlight\Crypto\`, for what the vectors do not ask: each hash's length and the
 * names it is found by, parts that are added to after a digest is taken, a digest kept as bytes,
 * the counts a bucket and a rollout refuse, bytes that are no text handed to a reader, a shared
 * key's name, its bytes and its refusal, which explains itself, and that only the extension makes
 * a digest or a refusal.
 */
final class CryptoClassesTest extends TestCase
{
    public function testEachHashHasTheLengthOfItsDigest(): void
    {
        $lengths = [];
        foreach (Hash::cases() as $hash) {
            $lengths[$hash->value] = [$hash->length(), \strlen($hash->digest('abc'))];
        }

        self::assertSame(
            ['SHA-1' => [20, 20], 'SHA-256' => [32, 32], 'SHA-384' => [48, 48], 'SHA-512' => [64, 64]],
            $lengths,
        );
        self::assertSame(hash('sha512', "\xFF\x00", true), Hash::Sha512->digest("\xFF\x00"));
    }

    public function testAMethodOfAHashTakesTheArgumentsItNames(): void
    {
        $calls = [
            ['length', [1], 'exactly 0 arguments, 1 given'],
            ['digest', [], 'exactly 1 argument, 0 given'],
        ];
        foreach ($calls as [$name, $given, $said]) {
            try {
                // Called as reflection calls it, which hands the arguments on as any call does.
                new ReflectionMethod(Hash::Sha256, $name)->invoke(Hash::Sha256, ...$given);
                self::fail("Hash::{$name}() took what it was given");
            } catch (ArgumentCountError $refused) {
                self::assertSame(Hash::class . "::{$name}() expects {$said}", $refused->getMessage());
            }
        }
    }

    public function testAHashIsFoundByItsNameInItsCaseAlone(): void
    {
        self::assertSame(
            [Hash::Sha256, null, null],
            [Hash::tryFrom('SHA-256'), Hash::tryFrom('sha-256'), Hash::tryFrom('SHA256')],
        );
    }

    public function testPartsAreAddedToAfterADigestIsTaken(): void
    {
        $parts = new Parts(Framing::Netstring, 'app/key/1');
        $chained = $parts->part('a');
        $first = $parts->digest();
        $parts->part("b\xFF");

        self::assertSame($parts, $chained);
        self::assertSame(Framing::Netstring, $parts->framing);
        self::assertSame(
            hash('sha256', '9:app/key/1,1:a,', true),
            $first->bytes(),
        );
        self::assertSame(hash('sha256', "9:app/key/1,1:a,2:b\xFF,"), $parts->digest()->hex());
        self::assertSame(hash('sha256', ''), Parts::untagged(Framing::BigEndian)->digest()->hex());
    }

    public function testADigestIsKeptAsItsBytes(): void
    {
        $digest = Digest::of('abc');
        $kept = Digest::fromBytes($digest->bytes());

        self::assertSame(Digest::LENGTH, \strlen($digest->bytes()));
        self::assertSame([$digest->hex(), $digest->hex()], [$kept->hex(), (string) $kept]);
        self::assertSame(substr($digest->hex(), 0, 32), $kept->halfHex());
        self::assertSame($digest->bucket(7), $kept->bucket(7));
        self::assertSame(0, $digest->bucket(1));
    }

    /** @return array<string, array{Closure(): mixed, string}> */
    public static function refused(): array
    {
        $digest = Digest::of('abc');

        return [
            'a digest of 31 bytes' => [
                static fn(): Digest => Digest::fromBytes(str_repeat("\0", 31)),
                'a digest is 32 bytes, not 31',
            ],
            'no buckets' => [
                static fn(): int => $digest->bucket(0),
                'a count of buckets is from 1 to 4294967295, not 0',
            ],
            'buckets past every word' => [
                static fn(): int => $digest->bucket(4_294_967_296),
                'a count of buckets is from 1 to 4294967295, not 4294967296',
            ],
            'buckets below zero' => [
                static fn(): int => Bucket::of('checkout', 'user-1', -1),
                'a count of buckets is from 1 to 4294967295, not -1',
            ],
            'a share below zero' => [
                static fn(): bool => Bucket::rollout('new-search', 'user-1', -1),
                'a share is a whole percent from 0, not -1',
            ],
        ];
    }

    /** @param Closure(): mixed $call */
    #[DataProvider('refused')]
    public function testWhatNoCountIsIsRefused(Closure $call, string $message): void
    {
        $refused = self::thrown($call);

        self::assertSame([ValueError::class, $message], [$refused::class, $refused->getMessage()]);
    }

    public function testTheMostBucketsAndEveryShareFromAHundredAreTaken(): void
    {
        self::assertLessThan(4_294_967_295, Digest::of('abc')->bucket(4_294_967_295));
        foreach ([100, 255, 256, PHP_INT_MAX] as $percent) {
            self::assertTrue(Bucket::rollout('new-search', 'user-0', $percent), (string) $percent);
        }
        self::assertFalse(Bucket::rollout('new-search', 'user-0', 0));
    }

    public function testBase64UrlIsReadInTheOneSpellingItIsWrittenIn(): void
    {
        self::assertSame(['_-8', "\xFF\xEF"], [Encoding::base64url("\xFF\xEF"), Encoding::fromBase64url('_-8')]);
        self::assertSame("\xFF\xEF\xFF", Encoding::fromBase64url('_-__'));
        foreach (['_-8=', '/+8', '_-9', '_ -8'] as $text) {
            self::assertNull(Encoding::fromBase64url($text), $text);
        }
    }

    public function testBytesThatAreNoTextAreNoSpellingAnEncoderWrites(): void
    {
        self::assertSame(
            [null, null, null, false],
            [
                Encoding::fromBase64("\xFF\xFF\xFF\xFF"),
                Encoding::fromBase64url("\xFF\xFF\xFF\xFF"),
                Encoding::fromHex("\xFF\xFF"),
                Encoding::isLowerHex("\xFF"),
            ],
        );
    }

    public function testLowerHexIsDigitsAndSmallLettersUpToF(): void
    {
        self::assertSame(
            [true, true, false, false, false],
            [
                Encoding::isLowerHex(''),
                Encoding::isLowerHex('0123456789abcdef'),
                Encoding::isLowerHex('0A'),
                Encoding::isLowerHex('0g'),
                Encoding::isLowerHex('0 '),
            ],
        );
    }

    public function testASharedKeyIsNamedAfterItsSecret(): void
    {
        $named = new SharedKey('key', 'RECORD_KEY');
        $of = SharedKey::of(new Secret('key', 'RECORD_KEY'));
        $unnamed = new SharedKey('key');

        self::assertSame(
            ['RECORD_KEY', '[REDACTED:RECORD_KEY]', 'RECORD_KEY', null, '[REDACTED]'],
            [$named->name, $named->redacted(), $of->name, $unnamed->name, $unnamed->redacted()],
        );
        self::assertSame(['key', 'key'], [$of->exposeBytes(), $named->exposeBytes()]);
        self::assertSame(['name' => 'RECORD_KEY', 'key' => '[REDACTED:RECORD_KEY]'], $named->__debugInfo());
        self::assertSame(
            $named->hmac(Hash::Sha256, 'a record'),
            hash_hmac('sha256', 'a record', 'key', true),
        );
        self::assertTrue($of->hmacHolds(Hash::Sha1, 'a record', hash_hmac('sha1', 'a record', 'key', true)));
        self::assertFalse($of->hmacHolds(Hash::Sha1, 'a record', ''));
    }

    public function testAKeyOfNoBytesIsRefusedByTheNameOfItsSecret(): void
    {
        foreach (
            [
                static fn(): SharedKey => new SharedKey('', 'RECORD_KEY'),
                static fn(): SharedKey => SharedKey::of(new Secret('', 'RECORD_KEY')),
            ] as $call
        ) {
            $refused = self::thrown($call);
            self::assertInstanceOf(KeyError::class, $refused);
            self::assertSame(InvalidArgumentException::class, get_parent_class($refused));
            self::assertSame(
                [
                    Reason::Invalid,
                    Reason::Invalid,
                    'invalid',
                    'RECORD_KEY',
                    'the key RECORD_KEY cannot be read: a value in it has a length or a size that no key of its'
                        . ' type has',
                ],
                [$refused->reason, $refused->reason(), $refused->kind(), $refused->name, $refused->getMessage()],
            );
            self::assertSame(
                [
                    'id' => 'crypto.unread',
                    'arguments' => [
                        'key' => ['id' => 'crypto.key.named', 'arguments' => ['name' => 'RECORD_KEY']],
                        'reason' => ['id' => 'crypto.reason.invalid', 'arguments' => []],
                    ],
                ],
                $refused->said(),
            );
        }
        $unnamed = self::thrown(static fn(): SharedKey => new SharedKey(''));
        self::assertInstanceOf(KeyError::class, $unnamed);
        self::assertNull($unnamed->name);
    }

    public function testAKeyThatCannotBeReadExplainsItselfAsTheCrateDoes(): void
    {
        $code = Code::declare('ACME_E0031', 500, 'Unkeyed', 'Fix the key.', 'https://acme.example/errors');
        $refused = self::thrown(static fn(): SharedKey => new SharedKey('', 'RECORD_KEY'));
        self::assertInstanceOf(Explain::class, $refused);
        $problem = $refused->explain($code);

        self::assertSame(
            [
                'ACME_E0031',
                'The key cannot be read.',
                'Nothing was signed, checked or sealed with it.',
                'Make a new key with a tool that writes keys, and give that one.',
                $refused->getMessage(),
            ],
            [$problem->code->code, $problem->what, $problem->means, $problem->todo, $problem->detail()],
        );
    }

    public function testASharedKeyIsNeitherWrittenNorSerialised(): void
    {
        $key = new SharedKey('key', 'RECORD_KEY');

        self::assertFalse(new ReflectionClass($key)->hasMethod('__toString'));
        try {
            serialize($key);
            self::fail('a shared key was serialised');
        } catch (Exception $refused) {
            self::assertSame('Serialization of \'' . SharedKey::class . '\' is not allowed', $refused->getMessage());
        }
    }

    public function testWhatOnlyTheExtensionMakesIsNotMadeElsewhere(): void
    {
        $made = [
            Digest::class => Digest::of(''),
            KeyError::class => self::thrown(static fn(): SharedKey => new SharedKey('')),
            Bucket::class => null,
            Encoding::class => null,
        ];
        $scope = self::class;
        foreach (array_keys($made) as $class) {
            self::assertSame("Call to private {$class}::__construct() from scope {$scope}", self::made($class));
        }
        foreach (array_filter($made) as $class => $object) {
            $refused = self::thrown(static fn(): mixed => new ReflectionMethod($class, '__construct')->invoke($object));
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
