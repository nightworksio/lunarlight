<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Webhook\BotFramework;
use Lunarlight\Webhook\Jwks;
use Lunarlight\Webhook\Key;
use Lunarlight\Webhook\OpenId;
use Lunarlight\Webhook\PrivateKey;
use Lunarlight\Webhook\Refused;
use Lunarlight\Webhook\Scheme;
use Lunarlight\Webhook\Sent;
use Lunarlight\Webhook\Signer;
use Lunarlight\Webhook\Unsigned;
use Lunarlight\Webhook\UnsignedReason;
use Lunarlight\Webhook\Verifier;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;

/**
 * Nothing a class of `Lunarlight\Webhook\` holds can be printed (AGENTS.md rule 3), as each other
 * component's test holds its own: each made holding a credential wherever it can hold one, printed
 * every way PHP prints an object and refused by `serialize`. A key, how a delivery was sent, a
 * verifier and a signer show the redaction of what they hold. The credentials here are made up, and
 * spelled in two halves so that no scanner reads them as real ones.
 */
final class WebhookPrintsNothingTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /**
     * Every class of webhook the extension registers objects of, as each other component's `made()`
     * lists its own.
     *
     * @return array<string, array{(Closure(): object)|null, string}>
     */
    public static function made(): array
    {
        // An issuer's set as it publishes it, the openid vectors'.
        $jwks = OpenIdPrintsNothingTest::idToken()['jwks'];

        return [
            Refused::class => [
                static fn(): object => Refused::unkept(
                    new RuntimeException('postgres://lunarlight:' . self::SECRET . '@db.example.test is away'),
                ),
                self::SHOWN,
            ],
            Unsigned::class => [static fn(): object => new Unsigned(UnsignedReason::WrongKey), self::SHOWN],
            Key::class => [static fn(): object => new Key(self::SECRET, 'first'), self::SHOWN],
            Sent::class => [
                static fn(): object => new Sent('POST', 'https://user:' . self::SECRET . '@example.test/hook'),
                self::SHOWN,
            ],
            Scheme::class => [static fn(): object => Scheme::token('X-Token'), self::SHOWN],
            Verifier::class => [static fn(): object => new Verifier('stripe', new Key(self::SECRET)), self::SHOWN],
            'Lunarlight\\Webhook\\Verified' => [
                static fn(): object => new Verifier(Scheme::token('X-Token'), self::SECRET)
                    ->verify(['X-Token' => self::SECRET], self::SECRET),
                self::SHOWN,
            ],
            OpenId::class => [
                static fn(): object => new OpenId(
                    ['https://issuer.example.test'],
                    'audience',
                    self::SECRET . '@example.test',
                ),
                self::SHOWN,
            ],
            Jwks::class => [static fn(): object => Jwks::read($jwks), self::SHOWN],
            // A bot's app id is the audience each of its tokens names, which a dump shows as a key's id.
            BotFramework::class => [
                static fn(): object => new BotFramework('00000000-0000-0000-0000-000000000001'),
                self::SHOWN,
            ],
            // The ids of the keys a set publishes, which every caller may read.
            'Lunarlight\\Webhook\\Endorsement' => [
                static fn(): object => BotFramework::endorsement(Jwks::read($jwks), 'msteams'),
                self::SHOWN,
            ],
            PrivateKey::class => [static fn(): object => new PrivateKey(self::pem(), 'k1'), self::keyShown()],
            Signer::class => [static fn(): object => new Signer('stripe', self::SECRET), self::SHOWN],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string $held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, $held);
    }

    /**
     * An Ed25519 private key as PKCS #8 in PEM, made from its DER here, so that no key is written
     * in a file: its algorithm's identifier, and a seed of bytes that spell {@see self::SHOWN}.
     */
    private static function pem(): string
    {
        return '-----BEGIN ' . "PRIVATE KEY-----\n" . chunk_split(base64_encode(self::der()), 64, "\n")
            . '-----END ' . "PRIVATE KEY-----\n";
    }

    /** The key's DER: the identifier of Ed25519 in PKCS #8, then its 32 bytes of seed. */
    private static function der(): string
    {
        return hex2bin('302e020100300506032b657004220420') . str_pad(self::SHOWN, 32, '.');
    }

    /**
     * What no printing of the key may show: its seed as the PEM writes it, from the first of its
     * characters that the identifier before it has no part in.
     */
    private static function keyShown(): string
    {
        return substr(base64_encode(self::der()), 24, 20);
    }
}
