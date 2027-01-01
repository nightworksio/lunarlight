<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use Error;
use Exception;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\AlternativeName;
use Lunarlight\Crypto\Attribute;
use Lunarlight\Crypto\Authority;
use Lunarlight\Crypto\BasicConstraints;
use Lunarlight\Crypto\Certificate;
use Lunarlight\Crypto\ChainError;
use Lunarlight\Crypto\ChainReason;
use Lunarlight\Crypto\Check;
use Lunarlight\Crypto\Compact;
use Lunarlight\Crypto\CryptoError;
use Lunarlight\Crypto\Curve;
use Lunarlight\Crypto\Extension;
use Lunarlight\Crypto\Failure;
use Lunarlight\Crypto\Jwk;
use Lunarlight\Crypto\Jws;
use Lunarlight\Crypto\JwsError;
use Lunarlight\Crypto\JwsReason;
use Lunarlight\Crypto\KeyKind;
use Lunarlight\Crypto\MadeError;
use Lunarlight\Crypto\MadeReason;
use Lunarlight\Crypto\Name;
use Lunarlight\Crypto\NameConstraints;
use Lunarlight\Crypto\Named;
use Lunarlight\Crypto\NameKind;
use Lunarlight\Crypto\Network;
use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Crypto\Purpose;
use Lunarlight\Crypto\Reading;
use Lunarlight\Crypto\RevocationList;
use Lunarlight\Crypto\SelfSigned;
use Lunarlight\Crypto\SelfSignedAuthority;
use Lunarlight\Crypto\TagClass;
use Lunarlight\Crypto\X509Error;
use Lunarlight\Crypto\X509Reason;
use Lunarlight\Problem\Code;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Decoded;
use Lunarlight\Tests\Support\Files;
use Lunarlight\Tests\Support\Tables;
use Lunarlight\Tests\Support\Vector;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use ReflectionMethod;
use RuntimeException;
use Throwable;
use TypeError;
use ValueError;

/**
 * The X.509 classes of `Lunarlight\Crypto\` beyond what the vectors ask: a certificate made here
 * read back part by part, a chain checked to its roots and refused by the first rule it breaks, a
 * token whose `x5c` is checked, each refusal explained as the crate explains it, the bounds of a
 * certificate made held to `tables.json`, and only the extension makes an object of any of them.
 */
final class CryptoX509Test extends TestCase
{
    /** An Ed25519 key's seed. */
    private const string SEED = 'a seed of thirty-two bytes, made';

    public function testTheBoundsOfACertificateMadeAreTheCratesTables(): void
    {
        $made = Tables::of('crypto')['X509_MADE'];
        \assert(\is_array($made));

        self::assertSame(
            [$made['first_second'], $made['last_second'], $made['most_common_name']],
            [SelfSigned::FIRST_SECOND, SelfSigned::LAST_SECOND, SelfSigned::MOST_COMMON_NAME],
        );
        self::assertSame(Tables::of('crypto')['X509_MOST_NAMES'], Certificate::MOST_NAMES);
        self::assertSame(Tables::of('crypto')['X509_MOST_LIST_BYTES'], RevocationList::MOST_LIST_BYTES);
    }

    public function testARevocationListSaysWhenItIsGoodAndWhomItTakesBack(): void
    {
        $input = Vector::read(
            Files::repository('vectors/crypto/x509/chain/lists-take-back-the-key-s-own-certificate.json'),
        )->input;
        [$own, $above] = array_map(
            static fn(string $der): Certificate => Certificate::read(Decoded::base64($der)),
            $input->texts('chain'),
        );
        [, $list] = array_map(
            static fn(string $der): RevocationList => RevocationList::read(Decoded::base64($der)),
            $input->texts('lists'),
        );

        self::assertSame([true, false], [$list->names($own), $list->names($above)]);
        self::assertSame($above->subject()->der(), $list->issuer()->der());
        self::assertTrue($above->maySignLists());
        $at = static fn(int $second): bool => $list->holdsAt(new DateTimeImmutable("@{$second}"));
        $good = [$at($list->thisUpdate()), $at($list->nextUpdate())];
        self::assertSame([true, true], $good);
        self::assertSame([false, false], [$at($list->thisUpdate() - 1), $at($list->nextUpdate() + 1)]);
        self::assertSame(
            ['this_update' => $list->thisUpdate(), 'next_update' => $list->nextUpdate(), 'revoked' => 2],
            $list->__debugInfo(),
        );
        $digital = SelfSigned::of([Named::dns('db.internal')])->sign(self::key());
        self::assertFalse($digital->maySignLists());
    }

    public function testACheckIsHeldToRevocationListsAlone(): void
    {
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        $refused = self::thrown(static fn(): mixed => new Check([])->against(['list']));
        self::assertInstanceOf(TypeError::class, $refused);
        self::assertSame('a revocation list is a Lunarlight\Crypto\RevocationList', $refused->getMessage());
    }

    public function testTheNamesOfACertificateAreReadEachByItsKind(): void
    {
        $names = [];
        foreach (self::named() as $path) {
            foreach (self::namesOf($path) as $name) {
                $names[$name->kind()->value] ??= $name;
            }
        }
        $holds = array_map(static fn(AlternativeName $name): array => [
            $name->text() !== null,
            $name->octets() !== null,
            $name->name() !== null,
            $name->oid() !== null,
        ], $names);
        ksort($holds);
        self::assertSame([
            'address' => [false, true, false, false],
            'directory' => [false, false, true, false],
            'dns' => [true, false, false, false],
            'edi_party' => [false, true, false, false],
            'email' => [true, false, false, false],
            'other' => [false, true, false, true],
            'registered' => [true, false, false, false],
            'uri' => [true, false, false, false],
            'x400' => [false, true, false, false],
        ], $holds);

        $made = SelfSigned::of([Named::dns('db.internal'), Named::address("\xC0\x00\x02\x01")])->sign(self::key());
        $borne = $made->alternativeNames();
        self::assertCount(2, $borne);
        [$dns, $address] = $borne;
        self::assertSame([NameKind::Dns, 'db.internal'], [$dns->kind(), $dns->text()]);
        self::assertSame([NameKind::Address, "\xC0\x00\x02\x01"], [$address->kind(), $address->octets()]);
        self::assertSame(['kind' => 'dns', 'text' => 'db.internal'], $dns->__debugInfo());
        self::assertSame(['kind' => 'address', 'text' => null], $address->__debugInfo());
        self::assertNull($made->nameConstraints());
    }

    public function testAnAuthorityIssuesWithinItsNameConstraintsAlone(): void
    {
        [$holder, $key] = self::authority();
        $authority = Authority::of($holder, $key);
        $certified = PrivateKey::drawn(KeyKind::EcP256)->public();
        $issued = $authority->issue(SelfSigned::of([Named::dns('db.example.org')]), $certified);

        self::assertTrue($issued->key()->equals($certified));
        self::assertSame($holder->subject()->der(), $issued->issuer()->der());
        // At a moment the root holds too, as it is held to its own dates.
        new Check([$holder], new DateTimeImmutable('@' . $holder->notBefore()))->verify([$issued]);

        $constraints = $holder->nameConstraints() ?? self::fail('the authority is constrained');
        $constraints->permits($issued);
        $stray = SelfSigned::of([Named::dns('db.example.net')]);
        $outside = self::thrown(static fn() => $constraints->permits($stray->sign(self::key())));
        self::assertInstanceOf(ChainError::class, $outside);
        self::assertSame(ChainReason::OutsideConstraints, $outside->reason);

        $refused = self::thrown(static fn(): mixed => $authority->issue($stray, $certified));
        self::assertInstanceOf(MadeError::class, $refused);
        self::assertSame([MadeReason::OutsideConstraints, 'outside_constraints'], [$refused->reason, $refused->kind()]);
        self::assertSame('crypto.made.outside_constraints', $refused->said()['id'] ?? null);
        $unpaired = Authority::of($holder, self::key());
        $wrong = self::thrown(static fn(): mixed => $unpaired->issue($stray, $certified));
        self::assertInstanceOf(MadeError::class, $wrong);
        self::assertSame(MadeReason::Unpaired, $wrong->reason);
        $own = $stray->sign(self::key());
        $none = self::thrown(static fn(): mixed => Authority::of($own, self::key()));
        self::assertInstanceOf(MadeError::class, $none);
        self::assertSame(MadeReason::NotAnAuthority, $none->reason);

        $named = Authority::of($holder, PrivateKey::ed25519(new Secret(self::SEED, 'CA_KEY')));
        self::assertSame(['name' => 'CA_KEY', 'key' => '[REDACTED:CA_KEY]'], $named->__debugInfo());
    }

    public function testNamesThatAreNotReadAreHeldToNoConstraints(): void
    {
        [$holder] = self::authority();
        $constraints = $holder->nameConstraints() ?? self::fail('the authority is constrained');
        $unread = null;
        foreach (self::named() as $path) {
            $certificate = self::certificateOf($path);
            $refused = self::refusal(static fn(): mixed => $certificate->alternativeNames());
            if ($refused instanceof X509Error && $refused->reason === X509Reason::UnreadableName) {
                $unread = $certificate;
            }
        }
        $certificate = $unread ?? self::fail('a vector holds names that are not read');
        $refused = self::thrown(static fn() => $constraints->permits($certificate));
        self::assertInstanceOf(ChainError::class, $refused);
        self::assertSame(ChainReason::UncomparedName, $refused->reason);
    }

    public function testACertificateMadeIsReadBackPartByPart(): void
    {
        $key = self::key();
        $made = SelfSigned::of([Named::dns('db.internal'), Named::address("\xC0\x00\x02\x01")])
            ->withCommonName('Database')
            ->holding(0, 86_400)
            ->forPurposes([Purpose::Server, Purpose::Client])
            ->signedUnder(Algorithm::Ed25519)
            ->sign($key);
        $read = Certificate::read($made->der(), Reading::Strict);

        self::assertSame([3, false, 20], [$read->version(), $read->negativeSerial(), \strlen($read->serial())]);
        self::assertSame([0, 86_400], [$read->notBefore(), $read->notAfter()]);
        self::assertTrue($read->holdsAt(new DateTimeImmutable('@3600')));
        self::assertFalse($read->holdsAt(new DateTimeImmutable('@86401')));
        self::assertFalse($read->holdsAt());
        self::assertTrue($read->key()->equals($key->public()));
        self::assertSame(Algorithm::Ed25519, $read->signedWith($key->public()));
        self::assertNull($read->signedWith(PrivateKey::drawn(KeyKind::EcP256)->public()));
        self::assertTrue($read->understood());
        self::assertFalse($read->maySignCertificates());
        self::assertSame(['1.3.6.1.5.5.7.3.1', '1.3.6.1.5.5.7.3.2'], $read->purposes());

        $subject = $read->subject();
        self::assertSame($subject->der(), $read->issuer()->der());
        // The subject's DER is a SEQUENCE, written whole inside the certificate's.
        self::assertSame("\x30", $subject->der()[0]);
        self::assertStringContainsString($subject->der(), $made->der());
        self::assertGreaterThan(10, strlen($subject->der()));
        self::assertSame(
            ['Database', null, false],
            [$subject->text('2.5.4.3'), $subject->text('2.5.4.6'), $subject->isEmpty()],
        );
        $attribute = $subject->attributes()[0] ?? self::fail('the subject has its common name');
        self::assertInstanceOf(Attribute::class, $attribute);
        self::assertSame(
            ['2.5.4.3', 'Database', 'Database'],
            [$attribute->oid(), $attribute->value(), $attribute->text()],
        );
        self::assertSame([TagClass::Universal, false, 12], [
            $attribute->tag()->class,
            $attribute->tag()->constructed,
            $attribute->tag()->number,
        ]);
        self::assertSame(['attributes' => [['2.5.4.3', 'Database']]], $subject->__debugInfo());

        $oids = array_map(static fn(Extension $extension): string => $extension->oid(), $read->extensions());
        self::assertSame(['2.5.29.19', '2.5.29.15', '2.5.29.37', '2.5.29.17', '2.5.29.14'], $oids);
        $constraints = $read->extension('2.5.29.19') ?? self::fail('it has basic constraints');
        self::assertSame([true, "\x30\x00"], [$constraints->critical(), $constraints->value()]);
        self::assertNull($read->extension('2.5.29.32'));
        $basic = $read->basicConstraints() ?? self::fail('it says it is no authority');
        self::assertSame([false, null], [$basic->authority(), $basic->longestPath()]);
        self::assertSame(
            [
                'subject' => [['2.5.4.3', 'Database']],
                'issuer' => [['2.5.4.3', 'Database']],
                'not_before' => 0,
                'not_after' => 86_400,
            ],
            $read->__debugInfo(),
        );
    }

    public function testACertificateOfNoCommonNameHasAnEmptySubjectAndNoExtendedKeyUsage(): void
    {
        $read = SelfSigned::of([Named::address(str_repeat("\0", 15) . "\1")])->forPurposes([])->sign(self::key());

        self::assertTrue($read->subject()->isEmpty());
        self::assertNull($read->purposes());
        self::assertSame(['attributes' => []], $read->subject()->__debugInfo());
    }

    public function testAnAuthorityOfOnesOwnVouchesWithinItsNamesAndItsPathAlone(): void
    {
        $key = PrivateKey::drawn(KeyKind::EcP256);
        $own = SelfSignedAuthority::permitting('Home CA', ['home.example']);
        $holder = $own->sign($key);
        $certified = PrivateKey::drawn(KeyKind::EcP256)->public();
        $authority = Authority::of($holder, $key);
        $within = $authority->issue(SelfSigned::of([Named::dns('nas.home.example')]), $certified);
        new Check([$holder], new DateTimeImmutable('@1800000000'))->verify([$within]);

        // The same name and key with no constraint, which issues what the first refuses to.
        $wide = SelfSignedAuthority::ofAnyName('Home CA')->sign($key);
        self::assertNull($wide->nameConstraints());
        $outside = Authority::of($wide, $key)->issue(SelfSigned::of([Named::dns('bank.example')]), $certified);
        $refused = self::thrown(
            static fn() => new Check([$holder], new DateTimeImmutable('@1800000000'))->verify([$outside]),
        );
        self::assertInstanceOf(ChainError::class, $refused);
        self::assertSame(ChainReason::OutsideConstraints, $refused->reason);

        foreach ([
            'common_name' => static fn(): mixed => SelfSignedAuthority::ofAnyName(''),
            'name' => static fn(): mixed => SelfSignedAuthority::permitting('CA', ['*.home.example']),
            'unreadable_constraints' => static fn(): mixed => SelfSignedAuthority::permitting('CA', []),
            'dates' => static fn(): mixed => $own->holding(1, 0),
        ] as $kind => $refusal) {
            $unmade = self::thrown($refusal);
            self::assertInstanceOf(MadeError::class, $unmade, $kind);
            self::assertSame($kind, $unmade->kind());
        }
        self::assertSame(3, $own->withPathLength(3)->sign($key)->basicConstraints()?->longestPath());
        foreach ([-1, 4294967296] as $none) {
            $past = self::thrown(static fn(): mixed => $own->withPathLength($none));
            self::assertInstanceOf(ValueError::class, $past);
        }
        // An address is refused below names alone, and taken within a network given.
        $address = Named::address("\xC0\xA8\x01\x09");
        $addressed = Authority::of($wide, $key)->issue(SelfSigned::of([$address]), $certified);
        $check = static fn(Certificate $root): Check => new Check([$root], new DateTimeImmutable('@1800000000'));
        $beyond = self::thrown(static fn() => $check($holder)->verify([$addressed]));
        self::assertInstanceOf(ChainError::class, $beyond);
        self::assertSame(ChainReason::OutsideConstraints, $beyond->reason);
        $network = Network::of("\xC0\xA8\x01\x00", 24);
        $check(SelfSignedAuthority::permitting('Home CA', [], [$network])->sign($key))->verify([$addressed]);
        $alone = Network::of("\xC0\xA8\x01\x09");
        $check(SelfSignedAuthority::permitting('Home CA', [], [$alone])->sign($key))->verify([$addressed]);
        $networks = [25 => "\xC0\xA8\x01\x09", 33 => "\x00\x00\x00\x00", 300 => str_repeat("\0", 16)];
        foreach ($networks as $bits => $octets) {
            $past = self::thrown(static fn(): mixed => Network::of($octets, $bits));
            self::assertInstanceOf(MadeError::class, $past);
            self::assertSame(MadeReason::Network, $past->reason);
        }
        self::assertInstanceOf(ValueError::class, self::thrown(static fn(): mixed => Network::of('one')));
        self::assertNull($holder->purposes());
        self::assertSame(['1.3.6.1.5.5.7.3.1'], $own->forPurposes([Purpose::Server])->sign($key)->purposes());
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        $stray = self::thrown(static fn(): mixed => SelfSignedAuthority::permitting('CA', [], [1]));
        self::assertInstanceOf(TypeError::class, $stray);
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        $wrong = self::thrown(static fn(): mixed => SelfSignedAuthority::permitting('CA', [1]));
        self::assertInstanceOf(TypeError::class, $wrong);
    }

    public function testWhatIsNotMadeSaysWhyAndExplainsItselfAsTheCrateDoes(): void
    {
        $code = Code::declare('ACME_E0035', 400, 'Not made', 'Ask again.', 'https://acme.example/errors');
        $asked = SelfSigned::of([Named::dns('db.internal')]);
        $refusals = [
            'no_name' => static fn(): mixed => SelfSigned::of([]),
            'name' => static fn(): mixed => Named::dns('db.internal.'),
            'common_name' => static fn(): mixed => $asked->withCommonName(''),
            'dates' => static fn(): mixed => $asked->holding(1, 0),
            'algorithm' => static fn(): mixed => $asked->signedUnder(Algorithm::EcdsaP256Sha256)->sign(self::key()),
        ];
        foreach ($refusals as $kind => $refusal) {
            $refused = self::thrown($refusal);
            self::assertInstanceOf(MadeError::class, $refused, $kind);
            self::assertSame([MadeReason::from($kind), MadeReason::from($kind), $kind], [
                $refused->reason,
                $refused->reason(),
                $refused->kind(),
            ]);
            self::assertSame([$code->code, $refused->getMessage()], [
                $refused->explain($code)->code->code,
                $refused->explain($code)->detail(),
            ]);
        }

        // Past the bytes a certificate is read from, it is refused as one too large to read.
        $many = array_map(
            static fn(int $at): Named => Named::dns(str_repeat('a', 60) . ".{$at}." . str_repeat('b', 60)),
            range(1, 140),
        );
        $large = self::thrown(static fn(): mixed => SelfSigned::of($many)->sign(self::key()));
        self::assertInstanceOf(X509Error::class, $large);
        self::assertSame(X509Reason::TooLarge, $large->reason);

        // A key whose public half is not its own is refused by the signer.
        $drawn = PrivateKey::drawn(KeyKind::EcP256);
        $other = PrivateKey::drawn(KeyKind::EcP256)->public()->toSpki();
        $unpaired = PrivateKey::ec(
            Curve::P256,
            new Secret(substr($drawn->exposePkcs8(), 36, 32), 'EC_KEY'),
            substr($other, -65),
        );
        $signing = self::thrown(static fn(): mixed => $asked->sign($unpaired));
        self::assertInstanceOf(CryptoError::class, $signing);
        self::assertSame([Failure::Refused, 'EC_KEY'], [$signing->reason, $signing->name]);

        self::assertInstanceOf(ValueError::class, self::thrown(static fn(): mixed => Named::address('one')));
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        self::assertInstanceOf(TypeError::class, self::thrown(static fn(): mixed => SelfSigned::of(['db.internal'])));
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        self::assertInstanceOf(TypeError::class, self::thrown(static fn(): mixed => $asked->forPurposes(['server'])));
    }

    public function testACertificateThatIsNotReadSaysWhy(): void
    {
        $code = Code::declare('ACME_E0036', 400, 'Unread', 'Send it again.', 'https://acme.example/errors');
        $refused = self::thrown(static fn(): mixed => Certificate::read('no certificate'));
        self::assertInstanceOf(X509Error::class, $refused);

        self::assertSame([X509Reason::Malformed, X509Reason::Malformed, 'malformed'], [
            $refused->reason,
            $refused->reason(),
            $refused->kind(),
        ]);
        self::assertSame('the bytes are not one X.509 certificate in DER', $refused->getMessage());
        self::assertSame($refused->getMessage(), $refused->explain($code)->detail());
    }

    public function testAChainIsCheckedToItsRootsAndRefusedByTheFirstRuleItBreaks(): void
    {
        $code = Code::declare('ACME_E0037', 401, 'Not vouched for', 'Chain it.', 'https://acme.example/errors');
        $own = SelfSigned::of([Named::dns('db.internal')])->sign(self::key());
        $check = new Check([$own], new DateTimeImmutable('@3600'));

        // A certificate is never its own anchor, under any of the algorithms a check takes.
        foreach ([$check, $check->accepting([Algorithm::Ed25519]), $check->ignoringTheKeysDates()] as $each) {
            $refused = self::thrown(static fn() => $each->verify([$own]));
            self::assertInstanceOf(ChainError::class, $refused);
            self::assertSame([ChainReason::NoRoot, ChainReason::NoRoot, 'no_root'], [
                $refused->reason,
                $refused->reason(),
                $refused->kind(),
            ]);
            self::assertSame($refused->getMessage(), $refused->explain($code)->detail());
        }
        $empty = self::thrown(static fn() => $check->verify([]));
        self::assertInstanceOf(ChainError::class, $empty);
        self::assertSame([ChainReason::NoCertificate, 'empty'], [$empty->reason, $empty->kind()]);

        $accepted = Check::accepted();
        self::assertNotContains(Algorithm::RsaPkcs1Sha1, $accepted);
        self::assertContains(Algorithm::MlDsa87, $accepted);
        self::assertCount(11, $accepted);

        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        self::assertInstanceOf(TypeError::class, self::thrown(static fn(): mixed => new Check(['root'])));
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        self::assertInstanceOf(TypeError::class, self::thrown(static fn(): mixed => new Check([], 'now')));
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        self::assertInstanceOf(TypeError::class, self::thrown(static fn(): mixed => $check->accepting(['Ed25519'])));
    }

    public function testATokenCarriesItsCertificatesAndIsCheckedByTheirChain(): void
    {
        $own = SelfSigned::of([Named::dns('device.example')])->sign(self::key());
        $header = json_encode(['alg' => 'EdDSA', 'x5c' => [base64_encode($own->der())]], JSON_THROW_ON_ERROR);
        $token = Compact::read(Jws::sign(Algorithm::Ed25519, self::key(), $header, '{}')->expose());

        $carried = $token->certificates();
        self::assertCount(1, $carried);
        self::assertSame($own->der(), $carried[0]->der());

        $check = new Check([$own], new DateTimeImmutable('@3600'));
        $refused = self::thrown(static fn(): mixed => $token->verifyChained(Algorithm::Ed25519, $check));
        self::assertInstanceOf(JwsError::class, $refused);
        self::assertSame([JwsReason::Chain, 'no_root', ChainReason::NoRoot], [
            $refused->reason,
            $refused->kind(),
            $refused->chain(),
        ]);

        $plain = Compact::read(Jws::sign(Algorithm::Ed25519, self::key(), '{"alg":"EdDSA"}', '{}')->expose());
        $unknown = self::thrown(static fn(): mixed => $plain->certificates());
        self::assertInstanceOf(JwsError::class, $unknown);
        self::assertSame([JwsReason::UnknownKey, 'unknown_key', null], [
            $unknown->reason,
            $unknown->kind(),
            $unknown->chain(),
        ]);
    }

    public function testNoCertificateIsSerialisedAndOnlyTheExtensionMakesOne(): void
    {
        $made = SelfSigned::of([Named::dns('db.internal')]);
        $read = $made->sign(self::key());
        $objects = [
            Certificate::class => $read,
            Name::class => $read->subject(),
            Attribute::class => $read->subject()->attributes()[0] ?? null,
            Extension::class => $read->extensions()[0] ?? null,
            BasicConstraints::class => $read->basicConstraints(),
            Named::class => Named::dns('db.internal'),
            SelfSigned::class => $made,
            SelfSignedAuthority::class => SelfSignedAuthority::ofAnyName('CA'),
            Network::class => Network::of("\x7F\x00\x00\x01"),
            Authority::class => Authority::of(...self::authority()),
            AlternativeName::class => $read->alternativeNames()[0] ?? null,
            NameConstraints::class => self::authority()[0]->nameConstraints(),
            RevocationList::class => self::revocationList(),
            X509Error::class => self::thrown(static fn(): mixed => Certificate::read('')),
            ChainError::class => self::thrown(static fn() => new Check([])->verify([])),
            MadeError::class => self::thrown(static fn(): mixed => SelfSigned::of([])),
        ];
        $scope = self::class;
        foreach ($objects as $class => $object) {
            self::assertNotNull($object, $class);
            self::assertTrue(new ReflectionClass($class)->isFinal(), $class);
            // An exception's string is its message and trace, which hold nothing of a certificate.
            $stringed = new ReflectionClass($class)->hasMethod('__toString');
            self::assertSame($object instanceof Throwable, $stringed, $class);
            try {
                serialize($object);
                self::fail("{$class} was serialised");
            } catch (Exception $refused) {
                self::assertSame("Serialization of '{$class}' is not allowed", $refused->getMessage());
            }
            self::assertSame("Call to private {$class}::__construct() from scope {$scope}", self::made($class));
            $constructor = new ReflectionMethod($class, '__construct');
            $refused = self::thrown(static fn(): mixed => $constructor->invoke($object));
            self::assertSame(
                [Error::class, 'the object is not made: only the extension makes one'],
                [$refused::class, $refused->getMessage()],
                $class,
            );
        }
        try {
            serialize(new Check([]));
            self::fail('a check was serialised');
        } catch (Exception $refused) {
            self::assertSame("Serialization of 'Lunarlight\\Crypto\\Check' is not allowed", $refused->getMessage());
        }
    }

    /**
     * An authority whose name constraints permit `example.org`, and its key, of a vector.
     *
     * @return array{Certificate, PrivateKey}
     */
    private static function authority(): array
    {
        $path = Files::repository('vectors/crypto/x509/issue/ed25519-within-its-constraints.json');
        $input = Vector::read($path)->input;
        $key = Jwk::read(json_encode($input->any('authority_key'), JSON_THROW_ON_ERROR))->private();

        return [
            Certificate::read(Decoded::base64($input->text('authority'))),
            $key ?? self::fail('the key of an authority is private'),
        ];
    }

    /** The revocation list of a vector. */
    private static function revocationList(): RevocationList
    {
        $path = Files::repository('vectors/crypto/x509/list/of-two-certificates.json');

        return RevocationList::read(Decoded::base64(Vector::read($path)->input->text('der')));
    }

    /** @return list<string> the paths of the vectors of the names a certificate bears */
    private static function named(): array
    {
        $paths = glob(Files::repository('vectors/crypto/x509/names/*.json'));

        return $paths === false ? self::fail('the vectors are there') : $paths;
    }

    /** The certificate the vector at `path` holds. */
    private static function certificateOf(string $path): Certificate
    {
        return Certificate::read(Decoded::base64(Vector::read($path)->input->text('der')));
    }

    /**
     * The names of the certificate the vector at `path` holds, none where they are not read.
     *
     * @return list<AlternativeName>
     */
    private static function namesOf(string $path): array
    {
        try {
            return self::certificateOf($path)->alternativeNames();
        } catch (X509Error) {
            return [];
        }
    }

    /** @param Closure(): mixed $call */
    private static function refusal(Closure $call): ?Throwable
    {
        try {
            $call();
        } catch (Throwable $thrown) {
            return $thrown;
        }

        return null;
    }

    /** The Ed25519 key of {@see self::SEED}. */
    private static function key(): PrivateKey
    {
        return PrivateKey::ed25519(new Secret(self::SEED));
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
