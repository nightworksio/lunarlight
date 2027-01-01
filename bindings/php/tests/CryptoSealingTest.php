<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Error;
use Exception;
use Fiber;
use Lunarlight\Crypto\AgreementPrivateKey;
use Lunarlight\Crypto\AgreementPublicKey;
use Lunarlight\Crypto\AuthSecret;
use Lunarlight\Crypto\BoxPrivateKey;
use Lunarlight\Crypto\BoxPublicKey;
use Lunarlight\Crypto\Cipher;
use Lunarlight\Crypto\Coded;
use Lunarlight\Crypto\Coding;
use Lunarlight\Crypto\CryptoError;
use Lunarlight\Crypto\Failure;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Crypto\Reason;
use Lunarlight\Crypto\Sealing;
use Lunarlight\Crypto\SealingKey;
use Lunarlight\Crypto\SharedKey;
use Lunarlight\Crypto\Subscription;
use Lunarlight\Problem\Code;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Handed;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Random\Engine\Xoshiro256StarStar;
use Random\Randomizer;
use ReflectionClass;
use ReflectionMethod;
use RuntimeException;
use stdClass;
use Throwable;
use TypeError;
use WeakReference;

/**
 * What a key seals, agrees and opens, for what the vectors do not ask: what is drawn where the
 * caller hands no randomizer, a randomizer of another type or one that throws, each class's names
 * and bounds as the crate's tables write them, the keys read from base64url and from a secret, what
 * each shows and gives of itself, and that only the extension makes a refusal or a header.
 */
final class CryptoSealingTest extends TestCase
{
    /** A browser's point on P-256, from RFC 8291's example, in base64url. */
    private const string P256DH = 'BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8'
        . 'pZGH6SRpkNtoIAiw4';

    /** Its `auth` secret, in base64url. */
    private const string AUTH = 'BTBZMqHH6r4Tts7J_aSIgg';

    /** The browser's private key, in base64url. */
    private const string BROWSER = 'q1dXpw3UpT5VOmu_cf_v6ih07Aems3njxI-JWgLcM94';

    public function testTheBoundsAreTheCrates(): void
    {
        $tables = Tables::of('crypto');

        self::assertSame(
            [
                $tables['AUTH_LENGTH'],
                $tables['SALT_LENGTH'],
                $tables['FEWEST_RECORD_BYTES'],
                $tables['PUSH_RECORD_SIZE'],
                $tables['MOST_PUSH_BYTES'],
            ],
            [
                AuthSecret::LENGTH,
                Coding::SALT_LENGTH,
                Coding::FEWEST_RECORD_BYTES,
                Coding::PUSH_RECORD_SIZE,
                Coding::MOST_PUSH_BYTES,
            ],
        );
    }

    public function testASealingKeyIsThirtyTwoBytesAndSealsInItsOwnForm(): void
    {
        $bytes = str_repeat('k', 32);
        $key = new SealingKey($bytes, 'INVITE_KEY');
        $of = SealingKey::of(new Secret($bytes, 'INVITE_KEY'));
        self::assertSame(
            ['length' => SealingKey::LENGTH, 'purpose' => 'lunarlight/sealing-key/1', 'version' => SealingKey::VERSION],
            Tables::of('crypto')['SEALING_KEY'],
        );
        self::assertSame(
            ['INVITE_KEY', '[REDACTED:INVITE_KEY]', $bytes, 'INVITE_KEY', $bytes],
            [$key->name, $key->redacted(), $key->exposeBytes(), $of->name, $of->exposeBytes()],
        );
        self::assertSame([null, '[REDACTED]'], [new SealingKey($bytes)->name, new SealingKey($bytes)->redacted()]);
        self::assertSame(['name' => 'INVITE_KEY', 'key' => '[REDACTED:INVITE_KEY]'], $key->__debugInfo());

        $sealed = $key->seal('invitation 42', 'ada@example.com');
        self::assertSame([1 + 16 + 12 + 15 + 16, "\x01"], [\strlen($sealed), $sealed[0]]);
        self::assertSame('ada@example.com', $of->open('invitation 42', $sealed)->expose());
        $again = $key->seal('invitation 42', 'ada@example.com');
        self::assertNotSame(substr($sealed, 1, 28), substr($again, 1, 28), 'the salt and the nonce are drawn');

        foreach ([['invitation 43', $sealed], ['invitation 42', substr($sealed, 1)], ['', '']] as [$bound, $value]) {
            $refused = self::thrown(static fn(): Secret => $key->open($bound, $value));
            self::assertInstanceOf(CryptoError::class, $refused);
            self::assertSame([Failure::Unsealed, 'INVITE_KEY'], [$refused->reason, $refused->name]);
        }
        foreach ([0, 31, 33] as $length) {
            foreach ([
                static fn(): SealingKey => new SealingKey(str_repeat('k', $length), 'INVITE_KEY'),
                static fn(): SealingKey => SealingKey::of(new Secret(str_repeat('k', $length), 'INVITE_KEY')),
            ] as $made) {
                $invalid = self::thrown($made);
                self::assertInstanceOf(KeyError::class, $invalid);
                self::assertSame([Reason::Invalid, 'INVITE_KEY'], [$invalid->reason, $invalid->name]);
            }
        }
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        $wrong = self::thrown(static fn(): string => $key->seal('b', 'v', 'random'));
        self::assertInstanceOf(TypeError::class, $wrong);
    }

    public function testAValueSealedWithEachCipherOpensWithItAlone(): void
    {
        $key = new SharedKey('a key of some bytes', 'RECORD_KEY');
        $sealing = new Sealing('app/token/1', 'record-7');
        $chacha = $sealing->withCipher(Cipher::ChaCha20Poly1305);
        $sealed = $key->seal($sealing, 'the token');
        $other = $key->seal($chacha, 'the token');
        $lengths = Tables::of('crypto')['SEALED'];
        self::assertIsArray($lengths);
        self::assertSame(['nonce_length' => 12, 'salt_length' => 16, 'tag_length' => 16], $lengths);
        $around = $lengths['salt_length'] + $lengths['nonce_length'] + $lengths['tag_length'];

        self::assertSame(
            [
                'app/token/1',
                'record-7',
                Cipher::Aes256Gcm,
                Cipher::ChaCha20Poly1305,
                $around + \strlen('the token'),
            ],
            [$sealing->purpose, $sealing->bound, $sealing->cipher, $chacha->cipher, \strlen($sealed)],
        );
        self::assertSame('the token', $key->open($sealing, $sealed)->expose());
        self::assertSame('the token', $key->open($chacha, $other)->expose());
        $again = $key->seal($sealing, 'the token');
        self::assertNotSame(substr($sealed, 0, 16), substr($again, 0, 16), 'each salt is drawn');
        self::assertNotSame(substr($sealed, 16, 12), substr($again, 16, 12), 'each nonce is drawn');
        self::assertSame(['app/token/1', "app/token/1\0ChaCha20-Poly1305"], [$sealing->info(), $chacha->info()]);
        self::assertSame(['', Cipher::Aes256Gcm], [new Sealing('p')->bound, new Sealing('p')->cipher]);
        self::assertSame(
            [Cipher::ChaCha20Poly1305, null],
            [Cipher::tryFrom('ChaCha20-Poly1305'), Cipher::tryFrom('aes-256-gcm')],
        );

        $refused = self::thrown(static fn(): Secret => $key->open($chacha, $sealed));
        self::assertInstanceOf(CryptoError::class, $refused);
        self::assertSame(RuntimeException::class, get_parent_class($refused));
        self::assertSame(
            [
                Failure::Unsealed,
                Failure::Unsealed,
                'unsealed',
                'RECORD_KEY',
                'what was sealed under the key RECORD_KEY cannot be opened: it was sealed under another key,'
                    . ' for another purpose or bound to other data, or changed since',
                null,
            ],
            [
                $refused->reason,
                $refused->reason(),
                $refused->kind(),
                $refused->name,
                $refused->getMessage(),
                $refused->getPrevious(),
            ],
        );
    }

    public function testAValueOfTheEarlierFormOpensByNameAlone(): void
    {
        $key = new SharedKey("the App's key", 'APP');
        $token = new Sealing('token', 'bound');
        $earlier = hex2bin('000102030405060708090a0b47ec349fd84f0dda1c482d086372fa4ec7df8ddeac7f830d93c1');
        self::assertIsString($earlier);

        self::assertSame('ghs_minted', $key->openEarlier($token, $earlier)->expose());
        foreach ([
            static fn(): Secret => $key->open($token, $earlier),
            static fn(): Secret => $key->openEarlier($token, $key->seal($token, 'ghs_minted')),
            static fn(): Secret => $key->openEarlier(new Sealing('token', 'other'), $earlier),
            static fn(): Secret => $key->openEarlier($token, ''),
        ] as $opened) {
            $refused = self::thrown($opened);
            self::assertInstanceOf(CryptoError::class, $refused);
            self::assertSame(
                [Failure::Unsealed, 'APP', null],
                [$refused->reason, $refused->name, $refused->getPrevious()],
            );
        }
    }

    public function testWhatARandomizerThrowsIsBeforeTheRefusal(): void
    {
        $refused = self::thrown(static fn(): string => new SharedKey('k')->seal(
            new Sealing('p'),
            'v',
            new Randomizer(new Handed('')),
        ));

        self::assertInstanceOf(CryptoError::class, $refused);
        self::assertSame([Failure::Unsealable, null], [$refused->reason, $refused->name]);
        self::assertSame('no bytes are left to draw', $refused->getPrevious()?->getMessage());
    }

    public function testASeededRandomizerSealsTheSameEveryTime(): void
    {
        $key = new SharedKey('k');
        $seal = static fn(): string => $key->seal(new Sealing('p'), 'v', new Randomizer(new Xoshiro256StarStar(7)));

        self::assertSame($seal(), $seal());
    }

    /** @return array<string, array{Closure(mixed): mixed}> */
    public static function drawing(): array
    {
        $box = new BoxPrivateKey(str_repeat("\x07", 32))->public();
        $subscription = Subscription::fromBase64url(self::P256DH, new Secret(self::AUTH));

        return [
            'a sealed value' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(mixed $random): mixed => new SharedKey('k')->seal(new Sealing('p'), 'v', $random),
            ],
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            'a box' => [static fn(mixed $random): mixed => $box->seal('v', $random)],
            'a coded body' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(mixed $random): mixed => new SharedKey('k')->sealCoded(new Coding(4096), 'v', $random),
            ],
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            'a push message' => [static fn(mixed $random): mixed => $subscription->seal('v', 0, $random)],
        ];
    }

    /** @param Closure(mixed): mixed $sealed */
    #[DataProvider('drawing')]
    public function testEachDrawsFromPhpOrARandomizerAndNothingElse(Closure $sealed): void
    {
        self::assertNotSame($sealed(null), $sealed(null));
        $seeded = static fn(): Randomizer => new Randomizer(new Xoshiro256StarStar(3));
        self::assertSame($sealed($seeded()), $sealed($seeded()));
        foreach ([new stdClass(), 'random', 7] as $wrong) {
            $refused = self::thrown(static fn(): mixed => $sealed($wrong));
            self::assertSame(
                [TypeError::class, 'a Random\Randomizer was expected'],
                [$refused::class, $refused->getMessage()],
            );
        }
    }

    public function testARandomizerThatSealsAsItDrawsLeavesTheOuterDrawAlone(): void
    {
        $inner = new Randomizer(new Xoshiro256StarStar(5));
        $engine = new class ($inner) implements \Random\Engine {
            public function __construct(private readonly Randomizer $inner)
            {
            }

            public function generate(): string
            {
                new SharedKey('k')->seal(new Sealing('p'), 'v', $this->inner);

                return "\1\2\3\4\5\6\7\x08";
            }
        };
        $sealed = new SharedKey('k')->seal(new Sealing('p'), 'v', new Randomizer($engine));

        self::assertSame("\1\2\3\4\5\6\7\x08\1\2\3\4", substr($sealed, 0, 12));
    }

    /** A call in one fiber draws from its own randomizer while another's, begun after it, draws too. */
    public function testEachFiberDrawsFromTheRandomizerItWasHanded(): void
    {
        $fibers = ['a' => self::sealingInAFiber('a'), 'b' => self::sealingInAFiber('b')];
        foreach ($fibers as $fiber) {
            $fiber->start();
        }
        // A salt and then a nonce, each of draws of eight bytes: four in all.
        for ($draw = 0; $draw < 4; ++$draw) {
            foreach ($fibers as $fiber) {
                $fiber->resume();
            }
        }

        foreach ($fibers as $byte => $fiber) {
            self::assertSame(str_repeat($byte, 16 + 12), substr($fiber->getReturn(), 1, 16 + 12));
        }
    }

    public function testARandomizerIsLetGoOnceTheCallIsDone(): void
    {
        $random = new Randomizer(new Xoshiro256StarStar(5));
        $held = WeakReference::create($random);
        new SharedKey('k')->seal(new Sealing('p'), 'v', $random);
        unset($random);

        self::assertNull($held->get());
    }

    public function testABodyIsCodedAndReadBack(): void
    {
        $key = new SharedKey(str_repeat("\x01", 16));
        $coding = new Coding(25, 'key-1');
        $sealed = $key->sealCoded($coding, str_repeat('a', 20));
        $read = Coded::read($sealed);

        self::assertNotNull($read);
        self::assertSame([25, 'key-1'], [$coding->recordSize, $coding->keyId]);
        self::assertSame([16, 25, 'key-1'], [\strlen($read->salt), $read->coding->recordSize, $read->coding->keyId]);
        self::assertSame(substr($sealed, 16 + 4 + 1 + 5), $read->records);
        self::assertSame(str_repeat('a', 20), $key->openCoded($sealed)->expose());
        self::assertSame('', new Coding(18)->keyId);
        self::assertNull(Coded::read('short'));
        $uncodable = [new Coding(17), new Coding(-1), new Coding(1 << 32), new Coding(4096, str_repeat('k', 256))];
        foreach ($uncodable as $coding) {
            $refused = self::thrown(
                static fn(): string => $key->sealCoded($coding, 'v', new Randomizer(new Handed(''))),
            );
            self::assertInstanceOf(CryptoError::class, $refused);
            self::assertSame(
                [Failure::Uncodable, null, null],
                [$refused->reason, $refused->name, $refused->getPrevious()],
            );
        }
    }

    public function testABoxOpensForItsPrivateHalfAlone(): void
    {
        $private = new BoxPrivateKey(str_repeat("\x07", 32), 'BOX_KEY');
        $sealed = $private->public()->seal('the token');

        self::assertSame(\strlen('the token') + BoxPublicKey::SEAL_BYTES, \strlen($sealed));
        self::assertSame(BoxPrivateKey::LENGTH, \strlen($private->exposeBytes()));
        self::assertSame(BoxPublicKey::LENGTH, \strlen($private->public()->bytes()));
        self::assertSame('the token', $private->open($sealed)->expose());
        $of = BoxPrivateKey::of(new Secret(str_repeat("\x07", 32)));
        self::assertSame($private->public()->bytes(), $of->public()->bytes());
        self::assertSame(
            [
                'BOX_KEY',
                '[REDACTED:BOX_KEY]',
                str_repeat("\x07", 32),
                ['name' => 'BOX_KEY', 'key' => '[REDACTED:BOX_KEY]'],
            ],
            [$private->name, $private->redacted(), $private->exposeBytes(), $private->__debugInfo()],
        );
        $other = new BoxPrivateKey(str_repeat("\x08", 32), 'OTHER');
        $refused = self::thrown(static fn(): Secret => $other->open($sealed));
        self::assertInstanceOf(CryptoError::class, $refused);
        self::assertSame([Failure::Unsealed, 'OTHER'], [$refused->reason, $refused->name]);
        $small = self::thrown(static fn(): string => new BoxPublicKey(str_repeat("\0", 32))->seal('v'));
        self::assertInstanceOf(CryptoError::class, $small);
        self::assertSame([Failure::Refused, null], [$small->reason, $small->name]);
        $short = self::thrown(static fn(): BoxPrivateKey => BoxPrivateKey::of(new Secret('short', 'BOX_KEY')));
        self::assertInstanceOf(KeyError::class, $short);
        self::assertSame([Reason::Invalid, 'BOX_KEY'], [$short->reason, $short->name]);
    }

    public function testAKeyAgreesWithAPointAndOpensWhatIsPushedToIt(): void
    {
        $browser = AgreementPrivateKey::fromBase64url(new Secret(self::BROWSER, 'PUSH_KEY'));
        $auth = AuthSecret::fromBase64url(new Secret(self::AUTH, 'AUTH'));
        $subscription = new Subscription($browser->public(), $auth);
        $sealed = $subscription->seal('a message', 10);

        self::assertSame(self::P256DH, $subscription->public->base64url());
        self::assertSame(self::P256DH, AgreementPublicKey::fromBase64url(self::P256DH)->base64url());
        self::assertSame(AgreementPublicKey::LENGTH, \strlen($subscription->public->bytes()));
        self::assertSame($auth->exposeBytes(), $subscription->auth()->exposeBytes());
        self::assertSame('a message', $browser->openPush($auth, $sealed)->expose());
        self::assertSame(86 + 9 + 10 + 1 + 16, \strlen($sealed));
        self::assertSame(
            ['public' => self::P256DH, 'auth' => '[REDACTED:AUTH]'],
            $subscription->__debugInfo(),
        );
        self::assertSame(
            ['AUTH', '[REDACTED:AUTH]', ['name' => 'AUTH', 'key' => '[REDACTED:AUTH]'], AuthSecret::LENGTH],
            [$auth->name, $auth->redacted(), $auth->__debugInfo(), \strlen($auth->exposeBytes())],
        );
        self::assertSame(
            [
                'PUSH_KEY',
                '[REDACTED:PUSH_KEY]',
                ['name' => 'PUSH_KEY', 'key' => '[REDACTED:PUSH_KEY]'],
                AgreementPrivateKey::LENGTH,
            ],
            [$browser->name, $browser->redacted(), $browser->__debugInfo(), \strlen($browser->exposeBytes())],
        );

        $other = AgreementPrivateKey::of(new Secret(str_repeat("\x05", 32), 'OTHER'));
        $agreed = $browser->agree($other->public());
        self::assertSame($agreed->expose(), $other->agree($browser->public())->expose());
        self::assertSame([32, null], [\strlen($agreed->expose()), $agreed->name]);
        self::assertSame($auth->exposeBytes(), AuthSecret::of(new Secret($auth->exposeBytes()))->exposeBytes());
        self::assertSame($auth->exposeBytes(), new AuthSecret($auth->exposeBytes())->exposeBytes());
    }

    public function testWhatAPushIsRefusedIsRefusedFirst(): void
    {
        $subscription = Subscription::fromBase64url(self::P256DH, new Secret(self::AUTH));
        foreach ([[Coding::MOST_PUSH_BYTES, 1], [0, -1], [1, Coding::MOST_PUSH_BYTES]] as [$length, $padding]) {
            $refused = self::thrown(
                static fn(): string => $subscription->seal(
                    str_repeat('a', $length),
                    $padding,
                    new Randomizer(new Handed('')),
                ),
            );
            self::assertInstanceOf(CryptoError::class, $refused);
            self::assertSame([Failure::TooLong, 'too_long'], [$refused->reason, $refused->kind()], (string) $padding);
        }
        $scalar = new AgreementPrivateKey(str_repeat("\0", 32), 'ZERO');
        $zero = self::thrown(static fn(): AgreementPublicKey => $scalar->public());
        self::assertInstanceOf(CryptoError::class, $zero);
        self::assertSame([Failure::Refused, 'ZERO'], [$zero->reason, $zero->name]);
    }

    /** @return array<string, array{Closure(): mixed, Reason, ?string}> */
    public static function unread(): array
    {
        return [
            'a point of no base64url' => [
                static fn(): mixed => AgreementPublicKey::fromBase64url('BC!'),
                Reason::Encoding,
                null,
            ],
            'a point of bytes that are no text' => [
                static fn(): mixed => AgreementPublicKey::fromBase64url("\xFF"),
                Reason::Encoding,
                null,
            ],
            'a compressed point' => [
                static fn(): mixed => new AgreementPublicKey("\x02" . str_repeat("\1", 64)),
                Reason::Unsupported,
                null,
            ],
            'a scalar of no base64url' => [
                static fn(): mixed => AgreementPrivateKey::fromBase64url(new Secret("\xFF", 'PUSH_KEY')),
                Reason::Encoding,
                'PUSH_KEY',
            ],
            'a scalar of 31 bytes' => [
                static fn(): mixed => AgreementPrivateKey::of(new Secret(str_repeat("\1", 31), 'PUSH_KEY')),
                Reason::Invalid,
                'PUSH_KEY',
            ],
            'an auth secret of 15 bytes' => [
                static fn(): mixed => AuthSecret::fromBase64url(new Secret('BTBZMqHH6r4Tts7J_aSI', 'AUTH')),
                Reason::Invalid,
                'AUTH',
            ],
            'an auth secret of 17 bytes' => [
                static fn(): mixed => AuthSecret::of(new Secret(str_repeat("\1", 17), 'AUTH')),
                Reason::Invalid,
                'AUTH',
            ],
            'a subscription whose key is refused first' => [
                static fn(): mixed => Subscription::fromBase64url('!', new Secret('!', 'AUTH')),
                Reason::Encoding,
                null,
            ],
        ];
    }

    #[DataProvider('unread')]
    public function testAKeyThatCannotBeReadSaysWhy(Closure $read, Reason $reason, ?string $name): void
    {
        $refused = self::thrown($read);

        self::assertInstanceOf(KeyError::class, $refused);
        self::assertSame([$reason, $name], [$refused->reason, $refused->name]);
    }

    public function testWhatCannotBeDoneExplainsItselfAsTheCrateDoes(): void
    {
        $code = Code::declare('ACME_E0032', 500, 'Unsealed', 'Seal it again.', 'https://acme.example/errors');
        $refused = self::thrown(static fn(): Secret => new SharedKey('k', 'RECORD_KEY')->openCoded(''));
        self::assertInstanceOf(CryptoError::class, $refused);
        $problem = $refused->explain($code);

        self::assertSame(
            ['ACME_E0032', 'The sealed value cannot be opened.', $refused->getMessage()],
            [$problem->code->code, $problem->what, $problem->detail()],
        );
    }

    public function testNoKeyIsWrittenOrSerialised(): void
    {
        $keys = [
            new SealingKey(str_repeat("\1", 32)),
            new BoxPrivateKey(str_repeat("\1", 32)),
            new AgreementPrivateKey(str_repeat("\1", 32)),
            new AuthSecret(str_repeat("\1", 16)),
            Subscription::fromBase64url(self::P256DH, new Secret(self::AUTH)),
        ];
        foreach ($keys as $key) {
            $class = new ReflectionClass($key);
            self::assertTrue($class->isFinal(), $key::class);
            self::assertFalse($class->hasMethod('__toString'), $key::class);
            try {
                serialize($key);
                self::fail($key::class . ' was serialised');
            } catch (Exception $refused) {
                self::assertSame('Serialization of \'' . $key::class . '\' is not allowed', $refused->getMessage());
            }
        }
    }

    public function testWhatOnlyTheExtensionMakesIsNotMadeElsewhere(): void
    {
        $made = [
            CryptoError::class => self::thrown(static fn(): Secret => new SharedKey('k')->openCoded('')),
            Coded::class => Coded::read(new SharedKey('k')->sealCoded(new Coding(4096), 'v')),
        ];
        $scope = self::class;
        foreach ($made as $class => $object) {
            self::assertSame("Call to private {$class}::__construct() from scope {$scope}", self::made($class));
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

    /**
     * A fiber that seals with a randomizer of `$byte` alone, which waits before each draw.
     *
     * @return Fiber<mixed, mixed, string, mixed>
     */
    private static function sealingInAFiber(string $byte): Fiber
    {
        $engine = new class ($byte) implements \Random\Engine {
            public function __construct(private readonly string $byte)
            {
            }

            public function generate(): string
            {
                Fiber::suspend();

                return str_repeat($this->byte, 8);
            }
        };

        return new Fiber(static fn(): string => new SealingKey(str_repeat('k', 32))->seal(
            'bound',
            'v',
            new Randomizer($engine),
        ));
    }
}
