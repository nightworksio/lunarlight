<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Error;
use Exception;
use Lunarlight\Crypto\Der;
use Lunarlight\Crypto\DerElement;
use Lunarlight\Crypto\DerReader;
use Lunarlight\Crypto\Pem;
use Lunarlight\Crypto\PemError;
use Lunarlight\Crypto\PemReason;
use Lunarlight\Crypto\Tag;
use Lunarlight\Crypto\TagClass;
use Lunarlight\Problem\Code;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Said;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use ReflectionMethod;
use RuntimeException;
use Throwable;
use ValueError;

/**
 * The DER reader and writers and the PEM armour, for what the vectors do not ask: the bound of a
 * tag number as the crate's tables write it, a tag made of its parts, a reader asked for an element
 * it does not find, which takes nothing, the readers of a whole element, an integer and a bit
 * string that refuse, a length below zero, a block of a private key refused both ways and the
 * problem each refusal explains itself as, and that only the extension makes what it hands out.
 */
final class CryptoDerTest extends TestCase
{
    /** A `SEQUENCE` of the `INTEGER` 1 and an empty `OCTET STRING`. */
    private const string SEQUENCE = "\x30\x05\x02\x01\x01\x04\x00";

    public function testTheBoundOfATagNumberIsTheCrates(): void
    {
        $most = Tables::of('crypto')['MOST_TAG_NUMBER'];

        self::assertSame($most, \constant(Tag::class . '::MOST_TAG_NUMBER'));
        self::assertSame($most, new Tag(TagClass::PrivateUse, true, $most)->number);
    }

    /** @return iterable<string, array{Closure(): mixed}> */
    public static function numbers(): iterable
    {
        yield 'a tag below zero' => [static fn(): Tag => new Tag(TagClass::Universal, false, -1)];
        yield 'a tag past the most' => [static fn(): Tag => new Tag(TagClass::Universal, false, 1 << 28)];
        yield 'an explicit tag past the most' => [static fn(): Tag => Tag::explicit(1 << 28)];
        yield 'an implicit tag below zero' => [static fn(): Tag => Tag::implicit(-1)];
        yield 'a length below zero' => [static fn(): string => Der::header(Tag::explicit(0), -1)];
    }

    /** @param Closure(): mixed $call */
    #[DataProvider('numbers')]
    public function testANumberOutsideItsBoundsIsAValueError(Closure $call): void
    {
        self::assertInstanceOf(ValueError::class, self::thrown($call));
    }

    public function testATagIsMadeOfItsParts(): void
    {
        $sequence = Tag::fromByte(0x30) ?? self::fail('0x30 is a tag');
        $explicit = Tag::explicit(3);
        $implicit = Tag::implicit(3);

        self::assertTrue($sequence->equals(new Tag(TagClass::Universal, true, 16)));
        self::assertSame([TagClass::Context, true, 3], [$explicit->class, $explicit->constructed, $explicit->number]);
        self::assertSame([TagClass::Context, false, 3], [$implicit->class, $implicit->constructed, $implicit->number]);
        self::assertFalse($explicit->equals($implicit));
        self::assertSame([null, null, null], [Tag::fromByte(-1), Tag::fromByte(256), Tag::fromByte(0x1f)]);
        self::assertSame(
            ['class' => 'context', 'constructed' => true, 'number' => 3],
            $explicit->__debugInfo(),
        );
        self::assertSame(
            ['universal', 'application', 'context', 'private'],
            array_map(static fn(TagClass $class): string => $class->value, TagClass::cases()),
        );
    }

    public function testAReaderTakesNothingItDoesNotFind(): void
    {
        $reader = new DerReader(self::SEQUENCE);
        $sequence = new Tag(TagClass::Universal, true, 16);

        self::assertFalse(new DerReader(self::SEQUENCE)->isEmpty());
        self::assertNull($reader->element(Tag::explicit(0)));
        self::assertNull($reader->optional(Tag::explicit(0)));
        self::assertNull($reader->unsigned());
        $next = $reader->peek();
        self::assertTrue($next !== null && $next->equals($sequence));
        $content = $reader->element($sequence) ?? self::fail('a sequence is next');
        $after = new DerReader($reader->rest());
        self::assertSame(['', true], [$reader->rest(), $reader->isEmpty()]);
        self::assertSame([null, null], [$after->peek(), $after->any()]);

        $inner = new DerReader($content);
        self::assertSame("\x01", $inner->unsigned());
        self::assertNull($inner->optional(Tag::explicit(1)));
        self::assertSame('', $inner->optional(new Tag(TagClass::Universal, false, 4)));
        self::assertTrue($inner->isEmpty());
    }

    public function testAnElementIsReadWithAllItIsWrittenAs(): void
    {
        $element = new DerReader(self::SEQUENCE . "\x05\x00")->any() ?? self::fail('an element is first');

        self::assertSame(
            [self::SEQUENCE, substr(self::SEQUENCE, 2), 16],
            [$element->encoded(), $element->content(), $element->tag->number],
        );
        $shown = $element->__debugInfo();
        self::assertSame(['tag', 'length'], array_keys($shown));
        self::assertTrue($shown['tag']->equals($element->tag));
        self::assertSame(\strlen($element->content()), $shown['length']);
    }

    public function testAWholeElementAnIntegerAndABitStringAreReadOrRefused(): void
    {
        $sequence = new Tag(TagClass::Universal, true, 16);

        self::assertSame(substr(self::SEQUENCE, 2), Der::whole(self::SEQUENCE, $sequence));
        self::assertNull(Der::whole(self::SEQUENCE . "\x05\x00", $sequence));
        self::assertNull(Der::whole(self::SEQUENCE, Tag::explicit(0)));
        self::assertSame(["\x80", null, null, null], [
            Der::unsigned("\x00\x80"),
            Der::unsigned("\x80"),
            Der::unsigned("\x00\x01"),
            Der::unsigned(''),
        ]);
        self::assertSame(["\x04\x01", null, null], [Der::bits("\x00\x04\x01"), Der::bits("\x01\x04"), Der::bits('')]);
    }

    public function testWhatIsWrittenIsInItsOneSpelling(): void
    {
        $sequence = new Tag(TagClass::Universal, true, 16);

        self::assertSame(["\x30\x00", "\x30\x00"], [Der::write($sequence), Der::header($sequence, 0)]);
        self::assertSame("\x30\x82\x01\x00", Der::header($sequence, 256));
        self::assertSame(self::SEQUENCE, Der::write($sequence, Der::integer("\x00\x01"), "\x04\x00"));
        self::assertSame("\x02\x02\x00\xff", Der::integer("\xff"));
    }

    /** @return iterable<string, array{Closure(): mixed, PemReason}> */
    public static function refusals(): iterable
    {
        yield 'a private key armoured' => [
            static fn(): string => Pem::armour('PRIVATE KEY', 'x'),
            PemReason::PrivateKey,
        ];
        yield 'a private key read' => [
            static fn(): Pem => Pem::unarmour("-----BEGIN EC PRIVATE KEY-----\nAQ==\n-----END EC PRIVATE KEY-----\n"),
            PemReason::PrivateKey,
        ];
        yield 'a label with two spaces' => [static fn(): string => Pem::armour('PUBLIC  KEY', 'x'), PemReason::Label];
        yield 'no block' => [static fn(): Pem => Pem::unarmour('no block'), PemReason::Armour];
    }

    /** @param Closure(): mixed $call */
    #[DataProvider('refusals')]
    public function testABlockThatIsNotReadOrWrittenSaysWhy(Closure $call, PemReason $reason): void
    {
        $refused = self::thrown($call);
        self::assertInstanceOf(PemError::class, $refused);

        self::assertSame([$reason, $reason, $reason->value], [$refused->reason, $refused->reason(), $refused->kind()]);
        self::assertContains('crypto.pem.' . $reason->value, Said::ids($refused->said()));
    }

    public function testARefusalExplainsItselfAsTheCrateDoes(): void
    {
        $code = Code::declare('ACME_E0034', 422, 'Unread', 'Give one block.', 'https://acme.example/errors');
        $refused = self::thrown(static fn(): Pem => Pem::unarmour(''));
        self::assertInstanceOf(PemError::class, $refused);
        $problem = $refused->explain($code);

        self::assertSame([$code->code, $refused->getMessage()], [$problem->code->code, $problem->detail()]);
    }

    public function testABlockIsReadBackToWhatItWasMadeOf(): void
    {
        $block = Pem::armour('CERTIFICATE', 'der');
        $read = Pem::unarmour("\n  {$block}  \n");

        self::assertSame(["-----BEGIN CERTIFICATE-----\nZGVy\n-----END CERTIFICATE-----\n", 'CERTIFICATE', 'der'], [
            $block,
            $read->label,
            $read->der,
        ]);
    }

    public function testAPrivateKeyIsArmouredIntoASecretOfItsName(): void
    {
        $block = Pem::armourPrivate(new Secret('pkcs8', 'SIGNING_KEY'));
        $unnamed = Pem::armourPrivate(new Secret('pkcs8'));

        self::assertSame(['SIGNING_KEY', '[REDACTED:SIGNING_KEY]'], [$block->name, $block->redacted()]);
        self::assertSame("-----BEGIN PRIVATE KEY-----\ncGtjczg=\n-----END PRIVATE KEY-----\n", $block->expose());
        self::assertSame([null, $block->expose()], [$unnamed->name, $unnamed->expose()]);
    }

    public function testAnArmouredKeyGoesWhereItsKeyMay(): void
    {
        $block = Pem::armourPrivate(new Secret('pkcs8', 'SIGNING_KEY')->onlyTo(['sign.example']));
        self::assertSame(['sign.example'], $block->bound()?->hosts);
        self::assertSame('SIGNING_KEY', $block->misdirected('evil.example', true)?->secret);
        self::assertNull(Pem::armourPrivate(new Secret('pkcs8', 'SIGNING_KEY'))->bound());
    }

    public function testNothingHereIsSerialised(): void
    {
        $made = [
            new Tag(TagClass::Universal, false, 2),
            new DerReader(''),
            new DerReader(self::SEQUENCE)->any(),
            Pem::unarmour(Pem::armour('CERTIFICATE', '')),
        ];
        foreach ($made as $object) {
            self::assertNotNull($object);
            self::assertTrue(new ReflectionClass($object)->isFinal(), $object::class);
            try {
                serialize($object);
                self::fail($object::class . ' was serialised');
            } catch (Exception $refused) {
                self::assertSame('Serialization of \'' . $object::class . '\' is not allowed', $refused->getMessage());
            }
        }
    }

    public function testWhatOnlyTheExtensionMakesIsNotMadeElsewhere(): void
    {
        $made = [
            DerElement::class => new DerReader(self::SEQUENCE)->any(),
            Pem::class => Pem::unarmour(Pem::armour('CERTIFICATE', '')),
            PemError::class => self::thrown(static fn(): Pem => Pem::unarmour('')),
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
        $der = Der::class;
        self::assertSame("Call to private {$der}::__construct() from scope {$scope}", self::made($der));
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
