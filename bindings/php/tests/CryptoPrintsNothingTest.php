<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Crypto;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Decoded;
use Lunarlight\Tests\Support\Files;
use Lunarlight\Tests\Support\Handed;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Tests\Support\Vector;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Random\Randomizer;
use RuntimeException;

/**
 * Nothing a class of `Lunarlight\Crypto\` holds can be printed (AGENTS.md rule 3), as each other
 * component's test holds its own: each made holding a credential wherever it can hold one, printed
 * every way PHP prints an object and refused by `serialize`. A key, a secret, an auth secret and a
 * JWK show their redaction alone; a public key, a sealing and a coded body's header are no secret,
 * and show what they are. The credentials here are made up, and spelled in two halves so that no
 * scanner reads them as real ones.
 */
final class CryptoPrintsNothingTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** What no printing may show of an auth secret, which is 16 bytes. */
    private const string AUTH = 'n0t-a-real-one-4';

    /** A browser's point on P-256, from RFC 8291's example. */
    private const string POINT = 'BCVxsr7N/eNgVRqvHtD0zTZsEc6+VV+JvLexhqUzORcxaOzi6+AYWXvTBHm4bjyPjs7Vd8'
        . 'pZGH6SRpkNtoIAiw4=';

    /**
     * Every class of crypto the extension registers objects of, as each other component's `made()`
     * lists its own.
     *
     * @return array<string, non-empty-list<(Closure(): object)|string|null>>
     */
    public static function made(): array
    {
        return [
            // A key is held as a secret, which a dump shows redacted; parts are behind a digest, and
            // a digest is of what it was taken of.
            Crypto\SharedKey::class => [
                static fn(): object => new Crypto\SharedKey(self::SECRET, 'RECORD_KEY'),
                self::SHOWN,
            ],
            Crypto\SealingKey::class => [
                static fn(): object => new Crypto\SealingKey(str_pad(self::SECRET, 32, '.'), 'RECORD_KEY'),
                self::SHOWN,
            ],
            Crypto\KeyError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Crypto\SharedKey::of(new Secret('', 'RECORD_KEY')),
                ),
                self::SHOWN,
            ],
            Crypto\CryptoError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => new Crypto\SharedKey(self::SECRET, 'RECORD_KEY')
                        ->open(new Crypto\Sealing('app/token/1'), self::SECRET),
                ),
                self::SHOWN,
            ],
            Crypto\Parts::class => [
                static fn(): object => new Crypto\Parts(Crypto\Framing::Netstring, 'app/key/1')->part(self::SECRET),
                self::SHOWN,
            ],
            Crypto\Digest::class => [static fn(): object => Crypto\Digest::of(self::SECRET), self::SHOWN],
            Crypto\Bucket::class => [null, self::SHOWN],
            Crypto\Encoding::class => [null, self::SHOWN],
            // What a value is sealed for and how a body is coded are no secret; a coded body's
            // header holds nothing of the key it was coded under.
            Crypto\Sealing::class => [
                static fn(): object => new Crypto\Sealing('app/token/1', 'record-1'),
                self::SHOWN,
            ],
            Crypto\Coding::class => [static fn(): object => new Crypto\Coding(4096, 'key-1'), self::SHOWN],
            Crypto\Coded::class => [
                static fn(): object => Crypto\Coded::read(
                    new Crypto\SharedKey(self::SECRET)->sealCoded(new Crypto\Coding(4096), self::SECRET),
                ) ?? self::fail('a coded body has a header'),
                self::SHOWN,
            ],
            // The private half of a box's key pair and of an agreement's, and an auth secret, are
            // secrets; a public half is published, and a subscription shows its auth secret's
            // redaction.
            Crypto\BoxPrivateKey::class => [
                static fn(): object => new Crypto\BoxPrivateKey(self::key(), 'BOX_KEY'),
                self::SHOWN,
            ],
            Crypto\BoxPublicKey::class => [
                static fn(): object => new Crypto\BoxPrivateKey(self::key())->public(),
                self::SHOWN,
            ],
            Crypto\AgreementPrivateKey::class => [
                static fn(): object => new Crypto\AgreementPrivateKey(self::key(), 'PUSH_KEY'),
                self::SHOWN,
            ],
            Crypto\AgreementPublicKey::class => [
                static fn(): object => new Crypto\AgreementPublicKey(self::point()),
                self::SHOWN,
            ],
            Crypto\AuthSecret::class => [static fn(): object => new Crypto\AuthSecret(self::AUTH, 'AUTH'), self::AUTH],
            Crypto\Subscription::class => [
                static fn(): object => new Crypto\Subscription(
                    new Crypto\AgreementPublicKey(self::point()),
                    new Crypto\AuthSecret(self::AUTH),
                ),
                self::AUTH,
            ],
            // A private key is held as PKCS#8 in a secret, and so is a JWK's private or shared key;
            // a public key is published. What signs, checks and reads a key makes no object.
            Crypto\PrivateKey::class => [
                static fn(): object => Crypto\PrivateKey::ed25519(new Secret(self::key(), 'SIGNING_KEY')),
                self::SHOWN,
            ],
            Crypto\PublicKey::class => [
                static fn(): object => Crypto\PrivateKey::ed25519(new Secret(self::key()))->public(),
                self::SHOWN,
            ],
            Crypto\CoseKey::class => [
                static fn(): object => Crypto\PublicKey::fromCose(
                    "\xA4\x01\x01\x03\x27\x20\x06\x21\x58\x20" . str_pad(self::SHOWN, 32, '.'),
                ),
                self::SHOWN,
            ],
            // A JWK holds its key as its `k` member writes it, in base64url.
            Crypto\Jwk::class => [
                static fn(): object => Crypto\Jwk::readSecret(
                    new Secret('{"kty":"oct","k":"' . self::k() . '"}', 'JWK'),
                ),
                self::k(),
                self::SHOWN,
            ],
            // A set may hold private keys, and shows how many it holds alone; limits are no secret.
            Crypto\JwkSet::class => [
                static fn(): object => Crypto\JwkSet::read('{"keys":[{"kty":"oct","k":"' . self::k() . '"}]}'),
                self::k(),
                self::SHOWN,
            ],
            Crypto\Limits::class => [static fn(): object => new Crypto\Limits(), self::SHOWN],
            // A token is a bearer's credential and claims may hold one: each shows what names it alone.
            Crypto\Compact::class => [
                static fn(): object => Crypto\Compact::read(Crypto\Jws::compact(
                    Crypto\Jws::signingInput('{"alg":"HS256","kid":"one"}', self::SECRET),
                    self::SECRET,
                )->expose()),
                self::SHOWN,
            ],
            Crypto\Claims::class => [
                static fn(): object => new Crypto\Claims()->text('sub', self::SECRET),
                self::SHOWN,
            ],
            Crypto\Jws::class => [null, self::SHOWN],
            Crypto\JwsError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Crypto\Compact::read(self::SECRET)),
                self::SHOWN,
            ],
            Crypto\Key::class => [null, self::SHOWN],
            Crypto\Signer::class => [null, self::SHOWN],
            Crypto\Verifier::class => [null, self::SHOWN],
            Crypto\DrawError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Crypto\PrivateKey::drawn(
                        Crypto\KeyKind::Ed25519,
                        new Randomizer(new Handed(self::SHOWN)),
                    ),
                ),
                self::SHOWN,
            ],
            // DER may hold a private key: an element shows its tag and its length alone, and a reader
            // none of what it reads. A block of PEM is public, and a refusal names what is wrong,
            // never the text it read.
            Crypto\Tag::class => [static fn(): object => Crypto\Tag::explicit(0), self::SHOWN],
            Crypto\DerElement::class => [
                static fn(): object => new Crypto\DerReader(self::der())->any()
                    ?? throw new RuntimeException('an OCTET STRING is read'),
                self::SHOWN,
            ],
            Crypto\DerReader::class => [static fn(): object => new Crypto\DerReader(self::der()), self::SHOWN],
            Crypto\Der::class => [null, self::SHOWN],
            Crypto\Pem::class => [
                static fn(): object => Crypto\Pem::unarmour(Crypto\Pem::armour('CERTIFICATE', 'der')),
                self::SHOWN,
            ],
            Crypto\PemError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Crypto\Pem::unarmour(self::SECRET)),
                self::SHOWN,
            ],
            // A certificate is handed to whoever connects, and shows its names and its dates; what made
            // it shows nothing of the key it was signed with, and a refusal names what is wrong.
            Crypto\Certificate::class => [static fn(): object => self::certificate(), self::SHOWN],
            Crypto\Name::class => [static fn(): object => self::certificate()->subject(), self::SHOWN],
            Crypto\Attribute::class => [
                static fn(): object => self::certificate()->subject()->attributes()[0]
                    ?? throw new RuntimeException('a certificate made here has a common name'),
                self::SHOWN,
            ],
            Crypto\Extension::class => [
                static fn(): object => self::certificate()->extensions()[0]
                    ?? throw new RuntimeException('a certificate made here has extensions'),
                self::SHOWN,
            ],
            Crypto\BasicConstraints::class => [
                static fn(): object => self::certificate()->basicConstraints()
                    ?? throw new RuntimeException('a certificate made here says it is no authority'),
                self::SHOWN,
            ],
            Crypto\Check::class => [static fn(): object => new Crypto\Check([self::certificate()]), self::SHOWN],
            Crypto\Named::class => [static fn(): object => Crypto\Named::dns('db.internal'), self::SHOWN],
            Crypto\SelfSigned::class => [
                static fn(): object => Crypto\SelfSigned::of([Crypto\Named::dns('db.internal')]),
                self::SHOWN,
            ],
            Crypto\Network::class => [
                static fn(): object => Crypto\Network::of("\xC0\xA8\x01\x00", 24),
                self::SHOWN,
            ],
            Crypto\SelfSignedAuthority::class => [
                static fn(): object => Crypto\SelfSignedAuthority::permitting('CA', ['db.internal']),
                self::SHOWN,
            ],
            Crypto\AlternativeName::class => [
                static fn(): object => self::certificate()->alternativeNames()[0]
                    ?? throw new RuntimeException('a certificate made here has a name'),
                self::SHOWN,
            ],
            Crypto\NameConstraints::class => [
                static fn(): object => self::authority()->nameConstraints()
                    ?? throw new RuntimeException('the authority constrains names'),
                self::SHOWN,
            ],
            Crypto\RevocationList::class => [static fn(): object => self::revocationList(), self::SHOWN],
            // An authority holds its private key.
            Crypto\Authority::class => [
                static fn(): object => Crypto\Authority::of(
                    self::authority(),
                    Crypto\PrivateKey::ed25519(new Secret(self::key(), 'SIGNING_KEY')),
                ),
                self::SHOWN,
            ],
            Crypto\X509Error::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Crypto\Certificate::read(self::SECRET)),
                self::SHOWN,
            ],
            Crypto\ChainError::class => [
                static fn(): object => Printing::thrown(static fn() => new Crypto\Check([])->verify([])),
                self::SHOWN,
            ],
            // A password's hash is made of a password and holds its salt and its hash, which its
            // written form writes; how it is made and the bounds it is read within are no secret.
            Crypto\Hashing::class => [static fn(): object => Crypto\Hashing::bcrypt(4), self::SHOWN],
            Crypto\PasswordLimits::class => [static fn(): object => new Crypto\PasswordLimits(), self::SHOWN],
            Crypto\PasswordHash::class => [static fn(): object => self::passwordHash(), ...self::passwordHashParts()],
            Crypto\PasswordError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Crypto\PasswordHash::read(self::SECRET),
                ),
                self::SHOWN,
            ],
            // A bundling holds a bundle's password; a bundle holds the key, and is a Secret.
            Crypto\Bundling::class => [
                static fn(): object => Crypto\Bundling::of(new Secret(self::SECRET, 'BUNDLE_PASSWORD'))->named('db'),
                self::SHOWN,
            ],
            Crypto\Pkcs12::class => [null, self::SHOWN],
            // An unbundling holds the password too, and what is read the key.
            Crypto\Unbundling::class => [
                static fn(): object => Crypto\Unbundling::of(new Secret(self::SECRET, 'BUNDLE_PASSWORD')),
                self::SHOWN,
            ],
            Crypto\Unbundled::class => [
                static fn(): object => Crypto\Pkcs12::unbundled(
                    Crypto\Pkcs12::bundled(
                        self::certificate(),
                        Crypto\PrivateKey::ed25519(new Secret(self::key(), 'SIGNING_KEY')),
                        Crypto\Bundling::of(new Secret(self::SECRET)),
                    ),
                    Crypto\Unbundling::of(new Secret(self::SECRET)),
                ),
                self::SHOWN,
            ],
            Crypto\UnbundleError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Crypto\Pkcs12::unbundled(
                        new Secret(self::SECRET),
                        Crypto\Unbundling::of(new Secret(self::SECRET)),
                    ),
                ),
                self::SHOWN,
            ],
            Crypto\BundleError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Crypto\Pkcs12::bundled(
                        self::certificate(),
                        Crypto\PrivateKey::ed25519(new Secret(self::key(), 'SIGNING_KEY')),
                        Crypto\Bundling::of(new Secret(self::SECRET))->named(''),
                    ),
                ),
                self::SHOWN,
            ],
            // A VAPID key holds a private key and shows its public half and the private half's
            // redaction; a contact and claims are what every token says in the clear.
            Crypto\VapidKey::class => [
                static fn(): object => Crypto\VapidKey::fromBase64url(
                    self::base64url(new Crypto\AgreementPrivateKey(self::key())->public()->bytes()),
                    new Secret(self::base64url(self::key()), 'VAPID_KEY'),
                ),
                self::SHOWN,
            ],
            Crypto\Subject::class => [
                static fn(): object => Crypto\Subject::of('mailto:push@example.com'),
                self::SHOWN,
            ],
            Crypto\VapidClaims::class => [
                static fn(): object => Crypto\VapidClaims::of(
                    'https://push.example.net',
                    Crypto\Subject::of('mailto:push@example.com'),
                ),
                self::SHOWN,
            ],
            Crypto\Vapid::class => [null, self::SHOWN],
            Crypto\VapidError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Crypto\VapidKey::of(
                        Crypto\PrivateKey::ed25519(new Secret(self::key(), 'VAPID_KEY')),
                    ),
                ),
                self::SHOWN,
            ],
            Crypto\MadeError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Crypto\SelfSigned::of([Crypto\Named::dns('db.internal')])
                        ->signedUnder(Crypto\Algorithm::EcdsaP256Sha256)
                        ->sign(Crypto\PrivateKey::ed25519(new Secret(self::key(), 'SIGNING_KEY'))),
                ),
                self::SHOWN,
            ],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string ...$held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, ...$held);
    }

    public function testWhatIsOpenedIsASecretThatPrintsNothing(): void
    {
        $key = new Crypto\SharedKey(self::SECRET);
        $sealing = new Crypto\Sealing('app/token/1');
        $opened = $key->open($sealing, $key->seal($sealing, self::SECRET));

        self::assertSame(self::SECRET, $opened->expose());
        foreach (Printing::printed($opened) as $printer => $printed) {
            self::assertStringNotContainsString(self::SHOWN, $printed, $printer);
        }
    }

    /** A certificate made by the key of {@see self::key()}, which shows nothing of it. */
    private static function certificate(): Crypto\Certificate
    {
        return Crypto\SelfSigned::of([Crypto\Named::dns('db.internal')])
            ->sign(Crypto\PrivateKey::ed25519(new Secret(self::key(), 'SIGNING_KEY')));
    }

    /** The certificate of an authority whose name constraints permit one domain, of a vector. */
    private static function authority(): Crypto\Certificate
    {
        $path = Files::repository('vectors/crypto/x509/issue/ed25519-within-its-constraints.json');

        return Crypto\Certificate::read(Decoded::base64(Vector::read($path)->input->text('authority')));
    }

    /** The revocation list of a vector, which holds nothing of any key. */
    private static function revocationList(): Crypto\RevocationList
    {
        $path = Files::repository('vectors/crypto/x509/list/of-two-certificates.json');

        return Crypto\RevocationList::read(Decoded::base64(Vector::read($path)->input->text('der')));
    }

    /** `bytes` in base64url, without padding. */
    private static function base64url(string $bytes): string
    {
        return rtrim(strtr(base64_encode($bytes), '+/', '-_'), '=');
    }

    /** The `k` of a JWK of {@see self::SECRET}: it in base64url, without padding. */
    private static function k(): string
    {
        return self::base64url(self::SECRET);
    }

    /** The bcrypt hash of {@see self::SECRET}, salted with {@see self::AUTH}. */
    private static function passwordHash(): Crypto\PasswordHash
    {
        return Crypto\PasswordHash::salted(
            Crypto\Hashing::bcrypt(4)->belowFloor(),
            new Secret(self::SECRET, 'PASSWORD'),
            self::AUTH,
        );
    }

    /**
     * What no printing may show of {@see self::passwordHash()}: its written form, the salt and the
     * hash it writes after its cost, each in bcrypt's base64, and the salt's bytes.
     *
     * @return list<string>
     */
    private static function passwordHashParts(): array
    {
        $written = self::passwordHash()->written()->expose();
        self::assertSame(1, preg_match('/^\$2b\$04\$([.\/A-Za-z0-9]{22})([.\/A-Za-z0-9]{31})$/', $written, $parts));

        return [$written, $parts[1], $parts[2], self::AUTH];
    }

    /** An `OCTET STRING` of {@see self::key()}, as PKCS#8 holds an Ed25519 key's seed. */
    private static function der(): string
    {
        return "\x04\x20" . self::key();
    }

    /** A key of 32 bytes that holds {@see self::SHOWN}. */
    private static function key(): string
    {
        return str_pad(self::SHOWN, 32, '.');
    }

    /** The bytes of {@see self::POINT}. */
    private static function point(): string
    {
        $point = base64_decode(self::POINT, true);

        return $point === false ? self::fail('the point is base64') : $point;
    }
}
