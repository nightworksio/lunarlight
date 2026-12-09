<?php

declare(strict_types=1);

namespace Lunarlight\Crypto\Tests;

use Lunarlight\Crypto\Bucket;
use Lunarlight\Crypto\Digest;
use Lunarlight\Crypto\Framing;
use Lunarlight\Crypto\Parts;
use PHPUnit\Framework\TestCase;
use ValueError;

/**
 * A digest of framed parts, and the buckets and rollouts read from one, held to the answers the
 * Rust crate's unit tests hold it to; the shared vectors hold the rest.
 */
final class PartsTest extends TestCase
{
    /** @param list<string> $parts */
    private static function digest(Framing $framing, string $tag, array $parts): Digest
    {
        $digest = new Parts($framing, $tag);
        foreach ($parts as $part) {
            $digest->part($part);
        }

        return $digest->digest();
    }

    public function testANetstringIsItsLengthInDecimalItsBytesAndAComma(): void
    {
        self::assertSame(
            'a719384987db054d7d47384ad0be46af75965c1437f72fc114a07481f5d2c3ed',
            self::digest(Framing::Netstring, 'lunarlight-doctor/fingerprint/1', ['doctor', 'a', '', 'fine', '0'])
                ->hex(),
        );
        self::assertSame(
            hash('sha256', "3:tag,1:\xff,2:\xc3\xa9,", true),
            new Parts(Framing::Netstring, 'tag')->part("\xff")->part('é')->digest()->bytes,
        );
    }

    public function testAFixedLengthIsEightBytesInTheOrderItsFramingNames(): void
    {
        self::assertSame(
            hash('sha256', "\x03\0\0\0\0\0\0\0tag\x06\0\0\0\0\0\0\0\xffbytes", true),
            new Parts(Framing::LittleEndian, 'tag')->part("\xffbytes")->digest()->bytes,
        );
        self::assertSame(
            hash('sha256', "\0\0\0\0\0\0\0\x03tag\0\0\0\0\0\0\0\x06\xffbytes", true),
            new Parts(Framing::BigEndian, 'tag')->part("\xffbytes")->digest()->bytes,
        );
    }

    public function testNoTwoListsOfPartsAreTheSameBytes(): void
    {
        $lists = [
            ['t', ['ab', 'c']], ['t', ['a', 'bc']], ['t', ['abc']], ['t', ['a:', '']], ['t', ['a', ':']],
            ['t', []], ['t', ['']], ['ta', ['bc']],
        ];
        foreach (Framing::cases() as $framing) {
            $digests = array_map(
                static fn(array $list): string => self::digest($framing, $list[0], $list[1])->hex(),
                $lists,
            );
            self::assertCount(\count($lists), array_unique($digests), $framing->value);
        }
        self::assertSame(
            ['netstring', 'little_endian', 'big_endian'],
            array_map(static fn(Framing $framing): string => $framing->value, Framing::cases()),
        );
    }

    public function testADigestIsWrittenWholeOrHalfAndStaysOpenForMoreParts(): void
    {
        $whole = '000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f';
        $digest = Digest::fromBytes((string) hex2bin($whole));
        self::assertSame($whole, $digest->hex());
        self::assertSame(substr($whole, 0, 32), $digest->halfHex());
        self::assertSame($whole, (string) $digest);
        $parts = new Parts(Framing::BigEndian, 'tag');
        $first = $parts->digest();
        self::assertEquals($first, $parts->digest());
        self::assertNotEquals($first, $parts->part('more')->digest());
        foreach ([31, 33] as $length) {
            try {
                Digest::fromBytes(str_repeat("\0", $length));
                self::fail("{$length} bytes are a digest");
            } catch (ValueError $error) {
                self::assertSame("a digest is 32 bytes, not {$length}", $error->getMessage());
            }
        }
    }

    public function testThePartsAreNotPrinted(): void
    {
        $parts = new Parts(Framing::BigEndian, 'tag')->part('someone@example.com');
        $shown = print_r($parts, true);
        self::assertStringContainsString('BigEndian', $shown);
        self::assertStringNotContainsString('someone', $shown);
        self::assertSame(['framing' => Framing::BigEndian], $parts->__debugInfo());
    }

    public function testABucketIsTheFirstWordBelowTheLimitByItsRemainder(): void
    {
        // Worked out by Python's hashlib and the rule, outside every implementation.
        foreach ([1 => 0, 2 => 1, 3 => 0, 7 => 4, 100 => 31, 4294967295 => 871198731] as $count => $bucket) {
            self::assertSame($bucket, Bucket::of('checkout', 'user-1', $count), (string) $count);
        }
    }

    public function testADigestWhoseEightWordsArePastTheLimitIsHashedAgain(): void
    {
        $half = (1 << 31) + 1;
        self::assertSame(830934361, Bucket::of('checkout', 'subject-26', $half));
        self::assertSame(1045482566, Bucket::of('checkout', 'subject-9765', $half));
        $past = Digest::fromBytes(str_repeat("\xff", 32));
        $again = Digest::fromBytes(hash('sha256', str_repeat("\xff", 32), true));
        self::assertSame($again->bucket($half), $past->bucket($half));
        $below = Digest::fromBytes(str_repeat("\x80\0\0\x01", 7) . "\x80\0\0\0");
        self::assertSame(1 << 31, $below->bucket($half));
    }

    public function testACountOfBucketsIsFrom1To4294967295(): void
    {
        $digest = Digest::fromBytes(str_repeat("\xff\xff\xff\xfe", 8));
        self::assertSame(0, $digest->bucket(1));
        self::assertSame(4294967294, $digest->bucket(4294967295));
        foreach ([0, -1, 4294967296] as $count) {
            try {
                $digest->bucket($count);
                self::fail("{$count} is a count of buckets");
            } catch (ValueError $error) {
                self::assertSame(
                    "a count of buckets is from 1 to 4294967295, not {$count}",
                    $error->getMessage(),
                );
            }
        }
    }

    public function testEveryBucketIsAsLikelyAsEveryOther(): void
    {
        $seen = [0, 0, 0];
        for ($subject = 0; $subject < 3000; $subject++) {
            $seen[Bucket::of('spread', (string) $subject, 3)]++;
        }
        foreach ($seen as $had) {
            self::assertGreaterThan(900, $had);
            self::assertLessThan(1100, $had);
        }
    }

    public function testARolloutOnlyAddsSubjectsAsItsShareRises(): void
    {
        // `user-1`'s place in `new-search` is 26.
        self::assertFalse(Bucket::rollout('new-search', 'user-1', 0));
        self::assertFalse(Bucket::rollout('new-search', 'user-1', 26));
        self::assertTrue(Bucket::rollout('new-search', 'user-1', 27));
        self::assertTrue(Bucket::rollout('new-search', 'user-1', 100));
        self::assertTrue(Bucket::rollout('new-search', 'user-1', 1000));
        try {
            Bucket::rollout('new-search', 'user-1', -1);
            self::fail('-1 is a share');
        } catch (ValueError $error) {
            self::assertSame('a share is a percent from 0, not -1', $error->getMessage());
        }
    }

    public function testARolloutAndAnExperimentOfOneNameAreApart(): void
    {
        $both = 0;
        for ($subject = 0; $subject < 1000; $subject++) {
            $both += (int) (Bucket::of('same', "user-{$subject}", 2) === 0
                && Bucket::rollout('same', "user-{$subject}", 50));
        }
        self::assertGreaterThan(200, $both);
        self::assertLessThan(300, $both);
    }

    public function testAnUntaggedDigestIsItsPartsAlone(): void
    {
        self::assertSame(
            hash('sha256', "\x02\0\0\0\0\0\0\0ab\x01\0\0\0\0\0\0\0c", true),
            Parts::untagged(Framing::LittleEndian)->part('ab')->part('c')->digest()->bytes,
        );
        self::assertEquals(
            new Parts(Framing::Netstring, 'tag')->digest(),
            Parts::untagged(Framing::Netstring)->part('tag')->digest(),
        );
        self::assertEquals(
            Parts::untagged(Framing::BigEndian)->digest(),
            new Parts(Framing::BigEndian, null)->digest(),
        );
    }

    public function testADigestOfBytesIsTheirSha256(): void
    {
        self::assertSame(
            'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad',
            Digest::of('abc')->hex(),
        );
        self::assertSame(
            'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
            Digest::of('')->hex(),
        );
    }
}
