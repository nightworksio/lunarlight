<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Tests\Support\Files;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Tests\Support\Stopped;
use Lunarlight\Tests\Support\Vector;
use Lunarlight\Webhook\BotFramework;
use Lunarlight\Webhook\IdTokenRules;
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
 * Nothing a class of `Lunarlight\Webhook\` holds can be printed (AGENTS.md rule 3), as
 * NothingPrintsTest holds every other class the extension registers: each made holding a
 * credential wherever it can hold one, printed every way PHP prints an object and refused by
 * `serialize`. A key, how a delivery was sent, a verifier, a signer and what an ID token is held
 * to show the redaction of what they hold; an ID token shows its issuer and nothing of whom it is
 * about. The credentials here are made up, and spelled in two halves so that no scanner reads them
 * as real ones.
 */
final class WebhookPrintsNothingTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /**
     * Every class of webhook the extension registers objects of, as
     * {@see NothingPrintsTest::made()} lists those of the other components.
     *
     * @return array<string, array{(Closure(): object)|null, string}>
     */
    public static function made(): array
    {
        $token = self::idToken();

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
            Jwks::class => [static fn(): object => Jwks::read($token['jwks']), self::SHOWN],
            IdTokenRules::class => [
                static fn(): object => new IdTokenRules(
                    ['https://issuer.example.test'],
                    ['audience'],
                    null,
                    self::SECRET,
                    ['RS256'],
                    [],
                    ['sub' => self::SECRET],
                )->withAccessToken(self::SECRET)->withCode(self::SECRET)->withRequiredHashes(),
                self::SHOWN,
            ],
            'Lunarlight\\Webhook\\Screened' => [
                static fn(): object => $token['rules']->screen($token['token'], $token['clock']),
                $token['subject'],
            ],
            // A bot's app id is the audience each of its tokens names, which a dump shows as a key's id.
            BotFramework::class => [
                static fn(): object => new BotFramework('00000000-0000-0000-0000-000000000001'),
                self::SHOWN,
            ],
            // The ids of the keys a set publishes, which every caller may read.
            'Lunarlight\\Webhook\\Endorsement' => [
                static fn(): object => BotFramework::endorsement(Jwks::read($token['jwks']), 'msteams'),
                self::SHOWN,
            ],
            'Lunarlight\\Webhook\\IdToken' => [
                static fn(): object => $token['rules']
                    ->check($token['token'], Jwks::read($token['jwks']), $token['clock']),
                $token['subject'],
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
     * A token of the webhook vectors' that the rules accept, with its keys, its time and who it is
     * about, which only a method of what is made of it says.
     *
     * @return array{rules: IdTokenRules, token: string, jwks: string, clock: Stopped, subject: string}
     */
    private static function idToken(): array
    {
        $input = Vector::read(Files::repository('vectors/webhook/id-token/accepted.json'))->input;
        $token = $input->object('id_token');

        return [
            'rules' => self::rules($token->texts('issuers'), $token->texts('audiences')),
            'token' => $token->text('token'),
            'jwks' => Vector::json($token->any('jwks')),
            'clock' => Stopped::at($input->text('now')),
            'subject' => 'repo:org/plugin:ref:refs/heads/main',
        ];
    }

    /**
     * The rules of a token of `issuers` for `audiences`, signed by RSA, which ask nothing else.
     *
     * @param list<string> $issuers
     * @param list<string> $audiences
     */
    private static function rules(array $issuers, array $audiences): IdTokenRules
    {
        return new IdTokenRules($issuers, $audiences, null, null, ['RS256'], [], []);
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
