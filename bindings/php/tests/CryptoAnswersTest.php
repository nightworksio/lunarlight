<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Crypto\Certificate;
use Lunarlight\Crypto\Extension;
use Lunarlight\Crypto\Hashing;
use Lunarlight\Crypto\Reading;
use Lunarlight\Tests\Support\Decoded;
use Lunarlight\Tests\Support\Files;
use Lunarlight\Tests\Support\Tables;
use Lunarlight\Tests\Support\Vector;
use PHPUnit\Framework\TestCase;

/**
 * What the extension's crypto classes answer where neither the vectors nor the other tests hold the
 * value: each way of hashing's name, whether each meets the floor on either side of it, each
 * parameter of a way of hashing given alone beside the crate's others, and a certificate that marks
 * an extension critical that is not understood here, each with a value no default holds, so that a
 * method that answered anything else would be told apart.
 */
final class CryptoAnswersTest extends TestCase
{
    public function testEachWayOfHashingSaysItsName(): void
    {
        self::assertSame(
            ['argon2id', 'bcrypt', 'qt-pbkdf2-sha512', 'bcrypt'],
            [
                Hashing::argon2id()->name(),
                Hashing::bcrypt()->name(),
                Hashing::qtPbkdf2Sha512()->name(),
                Hashing::bcrypt(4)->belowFloor()->name(),
            ],
        );
    }

    public function testAWayOfHashingMeetsTheFloorAtItAndAboveItAlone(): void
    {
        $work = Hashing::FLOOR_ARGON2_WORK;
        $cost = Hashing::FLOOR_BCRYPT_COST;
        $iterations = Hashing::FLOOR_QT_ITERATIONS;

        self::assertSame(
            [true, true, true, true, true, true],
            array_map(
                static fn(Hashing $hashing): bool => $hashing->meetsFloor(),
                [
                    Hashing::argon2id(),
                    Hashing::argon2id(intdiv($work, 5), 5),
                    Hashing::bcrypt($cost),
                    Hashing::qtPbkdf2Sha512(),
                    Hashing::qtPbkdf2Sha512($iterations),
                    Hashing::bcrypt($cost + 1)->belowFloor(),
                ],
            ),
        );
        self::assertSame(
            [false, false, false],
            [
                Hashing::argon2id(intdiv($work, 5), 4)->meetsFloor(),
                Hashing::bcrypt($cost - 1)->meetsFloor(),
                Hashing::qtPbkdf2Sha512($iterations - 1)->meetsFloor(),
            ],
        );
    }

    public function testEachParameterGivenIsItsOwnAndEachLeftOutIsTheCrates(): void
    {
        /**
         * @var array{
         *     argon2id: array{lanes: int, memory: int, passes: int},
         *     bcrypt_cost: int,
         *     qt_iterations: int,
         * } $own
         */
        $own = Tables::of('crypto')['PASSWORD'];
        ['memory' => $memory, 'passes' => $passes, 'lanes' => $lanes] = $own['argon2id'];

        self::assertSame(
            [
                [65_537, $passes, $lanes, null, null],
                [$memory, 7, $lanes, null, null],
                [$memory, $passes, 3, null, null],
                [null, null, null, 13, null],
                [null, null, null, $own['bcrypt_cost'], null],
                [null, null, null, null, 250_001],
                [null, null, null, null, $own['qt_iterations']],
            ],
            array_map(
                static fn(Hashing $hashing): array => [
                    $hashing->memory(),
                    $hashing->passes(),
                    $hashing->lanes(),
                    $hashing->cost(),
                    $hashing->iterations(),
                ],
                [
                    Hashing::argon2id(65_537),
                    Hashing::argon2id(null, 7),
                    Hashing::argon2id(null, null, 3),
                    Hashing::bcrypt(13),
                    Hashing::bcrypt(),
                    Hashing::qtPbkdf2Sha512(250_001),
                    Hashing::qtPbkdf2Sha512(),
                ],
            ),
        );
    }

    public function testACertificateThatMarksAnExtensionCriticalThatIsNotKnownIsNotUnderstood(): void
    {
        $path = Files::repository('vectors/crypto/x509/chain/unknown-critical-extension.json');
        [$leaf] = Vector::read($path)->input->texts('chain');
        $read = Certificate::read(Decoded::base64($leaf), Reading::Lenient);

        self::assertFalse($read->understood());
        $critical = array_map(static fn(Extension $extension): bool => $extension->critical(), $read->extensions());
        self::assertContains(true, $critical);
    }
}
