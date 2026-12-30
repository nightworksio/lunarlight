<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use DateTimeImmutable;
use Error;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Tests\Support\Files;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\Stopped;
use Lunarlight\Tests\Support\Vector;
use Lunarlight\Webhook\BotFramework;
use Lunarlight\Webhook\Encoding;
use Lunarlight\Webhook\Hash;
use Lunarlight\Webhook\IdTokenRules;
use Lunarlight\Webhook\Jwks;
use Lunarlight\Webhook\Key;
use Lunarlight\Webhook\OpenId;
use Lunarlight\Webhook\PrivateKey;
use Lunarlight\Webhook\Proof;
use Lunarlight\Webhook\Reason;
use Lunarlight\Webhook\Refused;
use Lunarlight\Webhook\Scheme;
use Lunarlight\Webhook\Sent;
use Lunarlight\Webhook\Signer;
use Lunarlight\Webhook\Unsigned;
use Lunarlight\Webhook\UnsignedReason;
use Lunarlight\Webhook\Vendor;
use Lunarlight\Webhook\Verifier;
use PHPUnit\Framework\TestCase;
use stdClass;
use TypeError;
use ValueError;

/**
 * The extension's webhook classes as an application holds them, beyond what the vectors ask: what
 * each shows and keeps back, the enums' cases where their values are taken, and a delivery signed
 * and verified back under each kind of key.
 */
final class WebhookClassesTest extends TestCase
{
    use WebhookTables;

    /** The public half of RFC 8032's first key, whose PKCS#8 `pem()` reads. */
    private const string PUBLIC = 'd75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a';

    private const string AT = '2026-01-01T00:00:00Z';

    public function testAKeyAndWhereADeliveryWasSentAreGivenOnlyByExpose(): void
    {
        $key = new Key('whsec_' . 'n0t-a-real-one', 'k1');
        self::assertSame('k1', $key->id);
        self::assertSame('whsec_n0t-a-real-one', $key->expose());
        self::assertNull(new Key('k')->id);
        $sent = new Sent('POST', 'https://hooks.example/a?token=t');
        self::assertSame('POST', $sent->method);
        self::assertSame('https://hooks.example/a?token=t', $sent->expose());
    }

    public function testASchemeIsNamedByItsVendorOrItsHeader(): void
    {
        self::assertSame('stripe', Scheme::vendor(Vendor::Stripe)->name);
        self::assertSame('stripe', Scheme::vendor('stripe')->name);
        self::assertSame('X-Sig', Scheme::body('X-Sig', 'sha1=', Hash::Sha1, Encoding::Base64)->name);
        self::assertSame('X-Stamp', Scheme::stamped('X-Stamp')->name);
        self::assertSame('X-Token', Scheme::token('X-Token')->name);
    }

    public function testASchemesBoundsAreTheCratesAndAreNewSchemes(): void
    {
        self::assertSame(self::tables()['MOST_TOLERANCE'], Scheme::MOST_TOLERANCE);
        self::assertSame(self::tables()['MOST_SIGNATURES'], Scheme::MOST_SIGNATURES);
        $at = new DateTimeImmutable(self::AT);
        $headers = new Signer(Vendor::Stripe, 'key')->sign('a', $at);
        $later = new Stopped($at->modify('+10 minutes'));
        $stripe = Scheme::vendor(Vendor::Stripe);
        $wider = $stripe->withTolerance(600);
        self::assertNotSame($stripe, $wider);
        self::assertSame('stripe', $wider->name);
        self::assertSame(
            Proof::Signed,
            new Verifier($wider, 'key')->verify($headers, 'a', null, $later)->proof,
        );
        // The scheme it was made from keeps the vendor's own five minutes, and a tolerance past
        // the most is the most.
        foreach ([$stripe, $stripe->withTolerance(599), $stripe->withTolerance(-1)] as $narrower) {
            try {
                new Verifier($narrower, 'key')->verify($headers, 'a', null, $later);
                self::fail('a time outside the tolerance was taken');
            } catch (Refused $refused) {
                self::assertSame(Reason::OutsideTolerance, $refused->reason);
                self::assertSame('webhook.refused.outside_tolerance', $refused->said()['id'] ?? null);
            }
        }
        $past = $stripe->withTolerance(PHP_INT_MAX)->withMostSignatures(PHP_INT_MAX);
        $most = new Stopped($at->modify('+' . Scheme::MOST_TOLERANCE . ' seconds'));
        self::assertSame(Proof::Signed, new Verifier($past, 'key')->verify($headers, 'a', null, $most)->proof);
        // A number is taken whole, and one past every int as the nearer end too.
        $far = $stripe->withTolerance(1e30)->withMostSignatures(1e30);
        self::assertSame(Proof::Signed, new Verifier($far, 'key')->verify($headers, 'a', null, $most)->proof);
        try {
            new Verifier($stripe->withTolerance(599.9), 'key')->verify($headers, 'a', null, $later);
            self::fail('a fraction of a second widened the tolerance');
        } catch (Refused $refused) {
            self::assertSame(Reason::OutsideTolerance, $refused->reason);
        }
        foreach ([NAN, INF, -INF] as $none) {
            foreach ([$stripe->withTolerance(...), $stripe->withMostSignatures(...)] as $bound) {
                try {
                    $bound($none);
                    self::fail('a bound took what is no number');
                } catch (TypeError $refused) {
                    self::assertStringContainsString('is a number', $refused->getMessage());
                }
            }
        }
    }

    public function testADeliveryCarryingMoreSignaturesThanItsBoundIsMalformed(): void
    {
        $at = new DateTimeImmutable(self::AT);
        $signed = new Signer(Vendor::Stripe, 'key')->sign('a', $at);
        $name = array_key_first($signed);
        self::assertIsString($name);
        $twice = [$name => "{$signed[$name]},v1=" . str_repeat('0', 64)];
        $clock = new Stopped($at);
        $stripe = Scheme::vendor(Vendor::Stripe);
        foreach ([$stripe, $stripe->withMostSignatures(2)] as $taking) {
            self::assertSame(Proof::Signed, new Verifier($taking, 'key')->verify($twice, 'a', null, $clock)->proof);
        }
        // A bound below one is one, however far, and one with a fraction is taken whole.
        foreach ([1, 0, PHP_INT_MIN, -1.5, -1e30, 1.9] as $most) {
            try {
                new Verifier($stripe->withMostSignatures($most), 'key')->verify($twice, 'a', null, $clock);
                self::fail('a delivery carrying more signatures than its bound was taken');
            } catch (Refused $refused) {
                self::assertSame(Reason::Malformed, $refused->reason);
            }
        }
    }

    public function testAHashOrAnEncodingThatIsNullOrLeftOutIsTheDefault(): void
    {
        $at = new DateTimeImmutable(self::AT);
        $sha256 = ['X-Sig' => hash_hmac('sha256', 'a', 'key')];
        foreach ([
            Scheme::body('X-Sig'),
            Scheme::body('X-Sig', '', null, null),
            Scheme::body('X-Sig', encoding: 'hex'),
            Scheme::body('X-Sig', '', Hash::Sha256, null),
        ] as $scheme) {
            self::assertSame($sha256, new Signer($scheme, 'key')->sign('a', $at));
        }
        self::assertSame(
            ['X-Sig' => base64_encode(hash_hmac('sha256', 'a', 'key', true))],
            new Signer(Scheme::body('X-Sig', '', null, Encoding::Base64), 'key')->sign('a', $at),
        );
    }

    public function testASchemeOfWhatIsNoCaseOrNoneOfItsKindIsRefused(): void
    {
        foreach ([
            '"md5" is no hash' => static fn(): Scheme => Scheme::body('X-Sig', '', 'md5'),
            '"text" is no encoding of a signature' => static fn(): Scheme => Scheme::body(
                'X-Sig',
                encoding: Encoding::Text,
            ),
            '"nobody" is not a vendor of the catalogue' => static fn(): Scheme => Scheme::vendor('nobody'),
        ] as $message => $made) {
            try {
                $made();
                self::fail("{$message}, and it was taken");
            } catch (ValueError $refused) {
                self::assertSame($message, $refused->getMessage());
            }
        }
        foreach ([
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            'Vendor' => static fn(): Scheme => Scheme::vendor(Hash::Sha1),
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            'Hash' => static fn(): Scheme => Scheme::body('X', '', new stdClass()),
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            'Encoding' => static fn(): Scheme => Scheme::body('X', '', null, 1),
        ] as $enum => $made) {
            $message = "a case of Lunarlight\\Webhook\\{$enum} or its value was expected";
            try {
                $made();
                self::fail("{$message}, and it was taken");
            } catch (TypeError $refused) {
                self::assertSame($message, $refused->getMessage());
            }
        }
    }

    public function testADeliverySignedWithAKeysTextIsVerifiedWithIt(): void
    {
        $scheme = Scheme::body('X-Sig', 'sha1=', Hash::Sha1, Encoding::Base64);
        $at = new DateTimeImmutable(self::AT);
        $headers = new Signer($scheme, 'key')->sign('a', $at);
        self::assertSame(['X-Sig' => 'sha1=' . base64_encode(hash_hmac('sha1', 'a', 'key', true))], $headers);
        $verified = new Verifier($scheme, 'key')->verify($headers, 'a', null, new Stopped($at));
        self::assertSame(Proof::Signed, $verified->proof);
        // A scheme made here is named by its header, as it was given.
        self::assertSame('X-Sig', $verified->scheme);
    }

    public function testADeliverySignedWithAPrivateKeyIsVerifiedWithItsPublicHalf(): void
    {
        $key = new PrivateKey(self::pem(), 'k1');
        self::assertSame('k1', $key->id);
        self::assertNull(new PrivateKey(self::pem())->id);
        $at = new DateTimeImmutable(self::AT);
        $headers = new Signer(Vendor::Discord, $key)->sign('a', $at);
        self::assertSame(['x-signature-ed25519', 'x-signature-timestamp'], array_keys($headers));
        self::assertSame('1767225600', $headers['x-signature-timestamp']);
        $verified = new Verifier('discord', self::PUBLIC)->verify($headers, 'a', null, new Stopped($at));
        self::assertSame(Proof::Signed, $verified->proof);
        self::assertSame('discord', $verified->scheme);
        try {
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            new Signer('discord', 42);
            self::fail('a number was taken as a key');
        } catch (TypeError $refused) {
            self::assertSame('a key is a Key, its text or a PrivateKey', $refused->getMessage());
        }
        // A key that cannot be read is refused as it is made, not first when it signs.
        try {
            new PrivateKey('-----BEGIN PRIVATE KEY-----', 'k1');
            self::fail('a key that is no PEM was taken');
        } catch (Unsigned $refused) {
            self::assertSame(UnsignedReason::UnusableKey, $refused->reason);
        }
    }

    public function testTheExtensionsOwnClockTellsADeliverysTimeAsAPsr20ClockDoes(): void
    {
        $key = new PrivateKey(self::pem(), 'k1');
        $at = new DateTimeImmutable(self::AT);
        $headers = new Signer(Vendor::Discord, $key)->sign('a', $at);
        $verifier = new Verifier('discord', self::PUBLIC);
        $clock = new StoppedClock($at);
        self::assertSame(Proof::Signed, $verifier->verify($headers, 'a', null, $clock)->proof);
        $clock->advance(3_600_000);
        try {
            $verifier->verify($headers, 'a', null, $clock);
            self::fail('a delivery an hour old was taken');
        } catch (Refused $refused) {
            self::assertSame(Reason::OutsideTolerance, $refused->reason);
        }
        $later = Stopped::at('2026-01-01T01:00:00Z');
        try {
            $verifier->verify($headers, 'a', null, $later);
            self::fail('a delivery an hour old was taken');
        } catch (Refused $refused) {
            self::assertSame(Reason::OutsideTolerance, $refused->reason);
        }
    }

    public function testAHeaderThatIsNoTextIsReadAsPhpWritesItAndOneWithoutTextIsNot(): void
    {
        $verifier = new Verifier(Scheme::token('X-Token'), '42');
        $at = Stopped::at(self::AT);
        // @phpstan-ignore argument.type (a header PHP writes as a text, on purpose)
        $presented = $verifier->verify(['X-Token' => 42], '', null, $at);
        self::assertSame(Proof::Presented, $presented->proof);
        // A presented token names no id, and its scheme tells whose it is.
        self::assertNull($presented->id);
        self::assertSame('X-Token', $presented->scheme);
        // @phpstan-ignore argument.type (a header PHP writes as a text, on purpose)
        self::assertSame(Proof::Presented, $verifier->verify(['X-Token' => [42]], '', null, $at)->proof);
        // A null is a header that is there with no value: not missing, and not the token.
        foreach ([['X-Token' => null], ['X-Token' => [null]]] as $headers) {
            try {
                $verifier->verify($headers, '', null, $at);
                self::fail('a null was taken as the token');
            } catch (Refused $refused) {
                self::assertSame('malformed', $refused->reason->value);
            }
        }
        try {
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            $verifier->verify(['X-Token' => new stdClass()], '', null, $at);
            self::fail('an object with no text was read');
            // @phpstan-ignore catch.neverThrown (an Error, which no @throws names)
        } catch (Error $refused) {
            self::assertSame('Object of class stdClass could not be converted to string', $refused->getMessage());
        }
    }

    public function testAPushIsHeldToTheIssuersGivenOrToGooglesWhereNoneAreGiven(): void
    {
        $input = self::vector('google-pubsub/accepted');
        $headers = [];
        foreach ($input->list('headers') as $header) {
            self::assertIsArray($header);
            [$name, $value] = $header;
            self::assertIsString($name);
            self::assertIsString($value);
            $headers[$name] = $value;
        }
        $clock = Stopped::at($input->text('now'));
        $given = $input->object('openid');
        $keys = Jwks::read(Vector::json($given->any('jwks')));
        [$audience, $email] = [$given->text('audience'), $given->text('email')];
        $google = new OpenId(['https://accounts.google.com'], $audience, $email);
        foreach ([OpenId::google($audience, $email), $google] as $expected) {
            $verified = $expected->verify($headers, $keys, $clock);
            self::assertSame(Proof::Presented, $verified->proof);
            self::assertSame('openid', $verified->scheme);
        }
        try {
            new OpenId(['https://issuer.example'], $audience, $email)->verify($headers, $keys, $clock);
            self::fail('a token of another issuer was taken');
        } catch (Refused $refused) {
            self::assertSame('wrong_issuer', $refused->reason->value);
        }
    }

    public function testAKeySetGivesItsTextOnlyByExposeJson(): void
    {
        $json = '{"keys":[{"kty":"OKP","crv":"Ed25519","x":"11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo"}]}';
        self::assertSame($json, Jwks::read($json)->exposeJson());
    }

    public function testAnIdTokenSaysWhoIssuedItWhoItIsAboutAndItsClaims(): void
    {
        $input = self::vector('id-token/accepted');
        $token = $input->object('id_token');
        $clock = Stopped::at($input->text('now'));
        $rules = new IdTokenRules(
            $token->texts('issuers'),
            $token->texts('audiences'),
            null,
            null,
            ['RS256'],
            [],
            [],
        );
        $screened = $rules->screen($token->text('token'), $clock);
        self::assertSame('https://token.actions.example', $screened->issuer);
        self::assertSame('rsa-one', $screened->keyId);
        $checked = $rules->check($token->text('token'), Jwks::read(Vector::json($token->any('jwks'))), $clock);
        self::assertSame('https://token.actions.example', $checked->issuer);
        self::assertSame('repo:org/plugin:ref:refs/heads/main', $checked->subject());
        self::assertSame('org/plugin', $checked->claim('repository'));
        self::assertSame('42', $checked->claim('repository_id'));
        self::assertSame('true', $checked->claim('ref_protected'));
        self::assertNull($checked->claim('environment'));
        self::assertSame(Proof::Presented, $checked->verified->proof);
        self::assertSame('openid', $checked->verified->scheme);
        // Its expiry, and the minute of leeway the rules allow where they name none.
        self::assertEquals(new DateTimeImmutable('@1800000360'), $checked->verified->until);
    }

    public function testRulesThatRequireHashesAreNewRulesAndTheOldAcceptWhatTheyRefuse(): void
    {
        $input = self::vector('id-token/access-token-without-an-at-hash');
        $token = $input->object('id_token');
        $clock = Stopped::at($input->text('now'));
        $keys = Jwks::read(Vector::json($token->any('jwks')));
        $issued = new IdTokenRules(
            $token->texts('issuers'),
            $token->texts('audiences'),
            null,
            null,
            ['ES384'],
            [],
            [],
        )->withAccessToken($token->text('access_token'));
        $required = $issued->withRequiredHashes();
        self::assertNotSame($issued, $required);
        self::assertSame(Proof::Presented, $issued->check($token->text('token'), $keys, $clock)->verified->proof);
        try {
            $required->check($token->text('token'), $keys, $clock);
            self::fail('a token without an at_hash was taken where the hashes are required');
        } catch (Refused $refused) {
            self::assertSame('wrong_claim', $refused->reason->value);
            self::assertSame('at_hash', $refused->what);
        }
    }

    public function testTheBotFrameworkSTokenIsHeldToItsCloudItsBotAndItsChannel(): void
    {
        $input = self::vector('bot-framework/accepted');
        $given = $input->object('bot_framework');
        $clock = Stopped::at($input->text('now'));
        $headers = [];
        foreach ($input->list('headers') as $header) {
            self::assertIsArray($header);
            [$name, $value] = $header;
            self::assertIsString($name);
            self::assertIsString($value);
            $headers[$name][] = $value;
        }
        $keys = Jwks::read(Vector::json($given->any('jwks')));
        $bot = new BotFramework($given->text('app_id'));
        self::assertSame($given->text('app_id'), $bot->appId);
        self::assertSame('public', $bot->cloud);
        $checked = $bot->verify($headers, $keys, 'msteams', $clock);
        self::assertSame('https://api.botframework.com', $checked->issuer);
        // The claim in lower case, as the Bot Connector writes it: a name is read as it is written.
        self::assertSame('https://smba.trafficmanager.net/emea/', $checked->claim('serviceurl'));
        self::assertNull($checked->claim('serviceUrl'));
        self::assertSame(Proof::Presented, $checked->verified->proof);
        self::assertSame('openid', $checked->verified->scheme);
        // Five minutes past its expiry, the leeway the framework names.
        self::assertEquals(new DateTimeImmutable('@1800003900'), $checked->verified->until);
        foreach ([
            'wrong_issuer' => [new BotFramework($given->text('app_id'), 'us_government'), 'msteams'],
            'wrong_audience' => [new BotFramework('another-bot'), 'msteams'],
            'unknown_key' => [$bot, 'webchat'],
        ] as $reason => [$other, $channel]) {
            try {
                $other->verify($headers, $keys, $channel, $clock);
                self::fail("a token was taken that is refused as {$reason}");
            } catch (Refused $refused) {
                self::assertSame($reason, $refused->reason->value);
            }
        }
        // The key that signed it is endorsed for Teams, and passed over for Web Chat.
        $teams = BotFramework::endorsement($keys, 'msteams');
        self::assertSame(['bf-teams'], $teams->endorsed);
        self::assertSame(['bf-web'], $teams->passedOver);
        self::assertFalse($teams->passesOver('bf-teams'));
        $web = BotFramework::endorsement($keys, 'webchat');
        self::assertSame(['bf-web'], $web->endorsed);
        self::assertTrue($web->passesOver('bf-teams'));
        self::assertFalse($web->passesOver('a key no set publishes'));
        try {
            Jwks::read('{}');
            self::fail('a set that is not one was read');
        } catch (Refused $refused) {
            self::assertSame(Reason::UnusableKey, $refused->reason);
        }
        // A dump of a set shows the id of each member that names one, in the order of the set, a member it passes
        // over included, and its text redacted.
        $shown = Jwks::read('{"keys": [{"kid": "b"}, {"kty": "none"}, {"kid": "a"}]}')->__debugInfo();
        self::assertSame(['b', 'a'], $shown['ids']);
        self::assertArrayHasKey('json', $shown);
        // The keys endorsed are held to the bound of a set as they are written again, each `1e5` as `100000.0`: this
        // one is within the 256 KiB as it is read and past them as it is sorted.
        $numbers = implode(',', array_fill(0, 40_000, '1e5'));
        $grown = Jwks::read('{"keys": [{"endorsements": ["msteams"], "numbers": [' . $numbers . ']}]}');
        self::assertSame([], BotFramework::endorsement($grown, 'webchat')->endorsed);
        try {
            BotFramework::endorsement($grown, 'msteams');
            self::fail('a set past the bound was sorted');
        } catch (Refused $refused) {
            self::assertSame(Reason::UnusableKey, $refused->reason);
        }
        // A set that names its keys twice says two things to two readers, and is refused as it is read.
        try {
            Jwks::read('{"keys": [], "keys": []}');
            self::fail('a set that names its keys twice was read');
        } catch (Refused $refused) {
            self::assertSame(Reason::UnusableKey, $refused->reason);
        }
        // A cloud there is none of is refused in the engine's words, as a delivery naming it is.
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage('no cloud of the Bot Framework is named "moon"');
        new BotFramework($given->text('app_id'), 'moon');
    }

    /** The input of the webhook vector `case`. */
    private static function vector(string $case): Input
    {
        return Vector::read(Files::repository("vectors/webhook/{$case}.json"))->input;
    }

    /**
     * RFC 8032's first key as PKCS#8 in its armour, from crypto's fixtures, which keep every published key a
     * scanner of secrets would take for a leaked one.
     */
    private static function pem(): string
    {
        $body = trim(Files::read(Files::repository('crates/lunarlight-crypto/fixtures/rfc8037-a-pkcs8.b64')));

        return "-----BEGIN PRIVATE KEY-----\n{$body}\n-----END PRIVATE KEY-----\n";
    }
}
