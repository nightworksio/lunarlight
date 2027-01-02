<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\Certificate;
use Lunarlight\Crypto\ChainError;
use Lunarlight\Crypto\ChainReason;
use Lunarlight\Crypto\Check;
use Lunarlight\Crypto\Extension;
use Lunarlight\Crypto\Hashing;
use Lunarlight\Crypto\Reading;
use Lunarlight\Tests\Support\Decoded;
use Lunarlight\Tests\Support\Files;
use Lunarlight\Tests\Support\Tables;
use Lunarlight\Tests\Support\Vector;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * What the extension's crypto classes answer where neither the vectors nor the other tests hold the
 * value: each way of hashing's name, whether each meets the floor on either side of it, each
 * parameter of a way of hashing given alone beside the crate's others, a certificate that marks an
 * extension critical that is not understood here, and a chain that answers one thing under a rule
 * its check is given and another without it, each with a value no default holds, so that a method
 * that answered anything else would be told apart.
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

    /**
     * Each case of `x509/chain/` whose check is given a rule, the rule, and what the chain answers
     * with it and without it: null where it vouches for its key.
     *
     * @return iterable<string, array{Closure(Check): Check, ?ChainReason, ?ChainReason}>
     */
    public static function rules(): iterable
    {
        $accepting = static fn(Algorithm ...$accepted): Closure => static fn(Check $check): Check => $check->accepting(
            array_values($accepted),
        );

        yield 'algorithm-not-accepted' => [
            $accepting(
                Algorithm::RsaPkcs1Sha256,
                Algorithm::RsaPkcs1Sha384,
                Algorithm::RsaPkcs1Sha512,
                Algorithm::EcdsaP256Sha256,
                Algorithm::EcdsaP256Sha384,
                Algorithm::EcdsaP384Sha384,
                Algorithm::Ed25519,
                Algorithm::MlDsa44,
                Algorithm::MlDsa65,
                Algorithm::MlDsa87,
            ),
            ChainReason::UnacceptedAlgorithm,
            null,
        ];
        yield 'rsa-sha1-accepted' => [
            $accepting(Algorithm::RsaPkcs1Sha1, Algorithm::RsaPkcs1Sha256),
            null,
            ChainReason::NoRoot,
        ];
        yield 'leaf-expired-its-dates-set-aside' => [
            static fn(Check $check): Check => $check->ignoringTheKeysDates(),
            null,
            ChainReason::OutOfDate,
        ];
        yield 'root-given-out-of-date-its-dates-set-aside' => [
            static fn(Check $check): Check => $check->ignoringTheRootsDates(),
            null,
            ChainReason::RootOutOfDate,
        ];
    }

    /** @param Closure(Check): Check $rule */
    #[DataProvider('rules')]
    public function testAChainAnswersOneThingUnderARuleAndAnotherWithoutIt(
        Closure $rule,
        ?ChainReason $with,
        ?ChainReason $without,
    ): void {
        $input = Vector::read(Files::repository("vectors/crypto/x509/chain/{$this->dataName()}.json"))->input;
        $read = static fn(string $name): array => array_map(
            static fn(string $der): Certificate => Certificate::read(Decoded::base64($der)),
            $input->texts($name),
        );
        $check = new Check($read('roots'), new DateTimeImmutable('@' . $input->number('now')));
        $chain = $read('chain');

        self::assertSame([$with, $without], [self::answered($rule($check), $chain), self::answered($check, $chain)]);
    }

    /**
     * What `check` answers of `chain`: null where it vouches for its key, and otherwise why not.
     *
     * @param list<Certificate> $chain
     */
    private static function answered(Check $check, array $chain): ?ChainReason
    {
        try {
            $check->verify($chain);
        } catch (ChainError $refused) {
            return $refused->reason;
        }

        return null;
    }
}
