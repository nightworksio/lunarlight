<?php

declare(strict_types=1);

namespace Lunarlight\Crypto\Tests;

use Lunarlight\Crypto\Der;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Crypto\KeyKind;
use Lunarlight\Crypto\PublicKey;
use Lunarlight\Crypto\TagClass;
use PHPUnit\Framework\TestCase;

/**
 * The DER reader: tags of every class and form, numbers of more than one byte, and what is not read
 * left where it was; and an ML-DSA key, which no vector makes with another kind.
 */
final class DerTest extends TestCase
{
    public function testATagSaysItsClassItsFormAndItsNumber(): void
    {
        $tag = Der::explicit(3);
        self::assertSame(
            [TagClass::Context, true, 3],
            [Der::tagClass($tag), Der::tagConstructed($tag), Der::tagNumber($tag)],
        );
        self::assertSame(Der::tag(TagClass::Context, false, 1), Der::implicit(1));
        self::assertSame(Der::tag(TagClass::Universal, true, 16), Der::SEQUENCE);
        self::assertSame(Der::CONTEXT_0, Der::explicit(0));
        self::assertSame(Der::IMPLICIT_1, Der::implicit(1));
        self::assertSame(TagClass::Private, Der::tagClass(Der::tag(TagClass::Private, false, 9)));
        self::assertSame(TagClass::Application, Der::tagClass(Der::tag(TagClass::Application, true, 0)));
    }

    public function testATagIsWrittenAsItIsReadPast30InMoreThanOneByte(): void
    {
        foreach ([
            Der::SEQUENCE,
            Der::explicit(0),
            Der::implicit(30),
            Der::tag(TagClass::Universal, false, 31),
            Der::explicit(701),
            Der::tag(TagClass::Application, false, 128),
            Der::tag(TagClass::Private, true, Der::MOST_TAG_NUMBER),
        ] as $tag) {
            $reader = new Der(Der::write($tag, "\x01\x02"));
            self::assertSame("\x01\x02", $reader->element($tag));
            self::assertTrue($reader->empty());
        }
        self::assertSame("\xBF\x85\x3D\x00", Der::write(Der::explicit(701), ''));
    }

    public function testWhatIsNotReadIsLeftAsItWas(): void
    {
        $reader = new Der("\x02\x01\x80\x05\x00");
        self::assertNull($reader->unsigned());
        self::assertNull($reader->version());
        self::assertSame("\x02\x01\x80\x05\x00", $reader->rest());
        self::assertSame(Der::INTEGER, $reader->peek());
        self::assertNull(new Der('')->peek());
        self::assertSame("\x80", Der::unsignedOf("\x00\x80"));
        self::assertNull(Der::unsignedOf(null));
        $element = new Der("\x02\x01\x05")->any();
        self::assertSame(
            [Der::INTEGER, "\x05", "\x02\x01\x05"],
            [$element?->tag, $element?->content, $element?->encoded],
        );
    }

    public function testAnMlDsaKeyIsAsLongAsItsParameterSetSays(): void
    {
        $key = PublicKey::mlDsa(KeyKind::MlDsa44, str_repeat("\3", PublicKey::ML_DSA_44_LENGTH));
        self::assertSame([KeyKind::MlDsa44, 8 * PublicKey::ML_DSA_44_LENGTH, null, null], [
            $key->kind(),
            $key->bits(),
            $key->toJwk(),
            $key->toPkcs1(),
        ]);
        self::assertSame(
            [
                'kind' => 'ml_dsa',
                'parameters' => KeyKind::MlDsa44,
                'key' => str_repeat("\3", PublicKey::ML_DSA_44_LENGTH),
            ],
            $key->material(),
        );
        self::assertTrue(PublicKey::fromSpki($key->toSpki())->equals($key));
        $refused = [[KeyKind::MlDsa65, 1312, 'invalid'], [KeyKind::Ed25519, 32, 'unsupported']];
        foreach ($refused as [$kind, $length, $reason]) {
            try {
                PublicKey::mlDsa($kind, str_repeat("\3", $length));
                self::fail('the key was made');
            } catch (KeyError $error) {
                self::assertSame($reason, $error->kind);
            }
        }
    }
}
