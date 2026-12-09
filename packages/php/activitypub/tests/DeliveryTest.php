<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\Tests;

use Closure;
use DateTimeImmutable;
use Lunarlight\ActivityPub\ActivityPubError;
use Lunarlight\ActivityPub\Delivery;
use Lunarlight\ActivityPub\Fetch;
use Lunarlight\ActivityPub\Ids;
use Lunarlight\ActivityPub\Inbox;
use Lunarlight\ActivityPub\Outbox;
use Lunarlight\ActivityPub\Outcome;
use Lunarlight\ActivityPub\Owned;
use Lunarlight\ActivityPub\PublicKey;
use Lunarlight\ActivityPub\Rules;
use Lunarlight\ActivityPub\SigningKey;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use OpenSSLAsymmetricKey;
use PHPUnit\Framework\TestCase;

final class DeliveryTest extends TestCase
{
    // The Ed25519 key of RFC 8037, as a JWK and as an actor publishes it.
    private const string JWK = '{"kty":"OKP","crv":"Ed25519","d":"nWGxne_9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A","x":"11'
        . 'qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo"}';
    private const string PEM = "-----BEGIN PUBLIC "
        . "KEY-----\nMCowBQYDK2VwAyEA11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=\n-----END PUBLIC KEY-----\n";
    private const string KEY = 'https://social.example/users/ana#main-key';
    private const string ACTOR = 'https://social.example/users/ana';
    private const string NOW = '2027-01-15T08:00:00Z';
    private const string FOLLOW = '{"@context":"https://www.w3.org/ns/activitystreams","id":"https://social.example/us'
        . 'ers/ana#follows/1","type":"Follow","actor":"https://social.example/users/ana","object":"https://inbox.examp'
        . 'le/users/bo"}';

    private static function clock(int $seconds = 0): StoppedClock
    {
        return new StoppedClock(new DateTimeImmutable(self::NOW)->modify("+{$seconds} seconds"));
    }

    private static function key(): SigningKey
    {
        return SigningKey::fromJwk(Secret::of(self::JWK));
    }

    private static function owned(string $keyId = self::KEY, string $actor = self::ACTOR): Owned
    {
        return new Owned($keyId, $actor, PublicKey::fromPem(self::PEM));
    }

    private static function delivered(string $body = self::FOLLOW): Request
    {
        $request = Outbox::delivery('https://inbox.example/inbox', $body, new Ids(), 'tester/1.0');

        return Outbox::sign($request, self::KEY, self::key(), self::clock());
    }

    /**
     * The delivery an inbox receives of `request`, with each `Signature` header changed by `changed`.
     *
     * @param ?Closure(string): string $changed
     */
    private static function received(Request $request, ?Closure $changed = null): Delivery
    {
        $headers = [['Host', 'inbox.example']];
        foreach ($request->headers as [$name, $value]) {
            $shown = $value->expose();
            $headers[] = [$name, $changed !== null && $name === 'Signature' ? $changed($shown) : $shown];
        }

        return new Delivery($request->method, '/inbox', $headers, $request->exposedBody() ?? '');
    }

    /** The kind of the refusal `run` meets. */
    private static function refusal(Closure $run): string
    {
        try {
            $run();
        } catch (ActivityPubError $refused) {
            return $refused->kind;
        }
        self::fail('it was taken');
    }

    public function testADeliverySignedByTheOutboxIsTakenByTheInboxAsItsSenders(): void
    {
        $inbox = new Inbox('inbox.example');
        $signed = $inbox->check(self::received(self::delivered()), self::clock());
        self::assertSame(self::KEY, $signed->keyId());
        self::assertSame([...Inbox::COVERED, 'digest', 'content-type'], $signed->presented->covered);
        $verified = $signed->verify(self::owned(), new Rules());
        self::assertSame([self::ACTOR, 'Follow'], [$verified->actor, $verified->activity->kind]);
        self::assertSame('inbox.example', $inbox->host());
        self::assertSame(self::ACTOR, $signed->fetch(new Rules(), 'tester/1.0')->url->expose());
    }

    public function testAHeaderThatHoldsASecretIsSignedAsItIsSentAndNotAsItIsShown(): void
    {
        $signature = static function (SecretText $type): string {
            $request = new Request('POST', 'https://inbox.example/inbox', [['Content-Type', $type]], '{}', 1);

            return Outbox::sign($request, self::KEY, self::key(), self::clock())->header('signature')?->expose() ?? '';
        };
        self::assertSame(
            $signature(SecretText::of('application/activity+json')),
            $signature(SecretText::of(Secret::of('application/activity+json'))),
        );
    }

    public function testAnInboxDemandsWhatItIsToldWithinTheWindowItIsTold(): void
    {
        $delivery = self::received(self::delivered());
        $inbox = new Inbox('inbox.example');
        self::assertSame('uncovered', self::refusal(
            static fn() => $inbox->covering(
                ['(Request-Target)', 'Host', 'Date', 'Accept'],
            )->check($delivery, self::clock()),
        ));
        self::assertSame('stale', self::refusal(static fn() => $inbox->check($delivery, self::clock(600))));
        self::assertSame(self::KEY, $inbox->within(-900_000)->check($delivery, self::clock(600))->keyId());
        self::assertSame(
            'too_long',
            self::refusal(static fn() => $inbox->bounded(64, 16)->check($delivery, self::clock())),
        );
        self::assertSame(
            'misdirected',
            self::refusal(static fn() => new Inbox('other.example')->check($delivery, self::clock())),
        );
        $hostless = new Delivery(
            $delivery->method,
            $delivery->path,
            array_values(array_filter($delivery->headers, static fn(array $header): bool => $header[0] !== 'Host')),
            $delivery->body,
        );
        self::assertSame(
            'missing',
            self::refusal(static fn() => $inbox->covering(['date'])->check($hostless, self::clock())),
        );
        $hmac = self::received(
            self::delivered(),
            static fn(string $value): string => str_replace('hs2019', 'hmac-sha256', $value),
        );
        self::assertSame('algorithm', self::refusal(static fn() => $inbox->check($hmac, self::clock())));
    }

    public function testADeliveryIsVerifiedOnlyWithTheKeyItNamesOfTheAlgorithmItNamesForItsOwnActor(): void
    {
        $inbox = new Inbox('inbox.example');
        $signed = $inbox->check(self::received(self::delivered()), self::clock());
        self::assertSame(
            'misnamed',
            self::refusal(static fn() => $signed->verify(self::owned(self::ACTOR . '#other'))),
        );
        self::assertSame('impersonated', self::refusal(
            static fn() => $signed->verify(self::owned(actor: 'https://social.example/users/bo')),
        ));
        $renamed = self::received(
            self::delivered(),
            static fn(string $value): string => str_replace('hs2019', 'rsa-sha256', $value),
        );
        self::assertSame(
            'algorithm',
            self::refusal(static fn() => $inbox->check($renamed, self::clock())->verify(self::owned())),
        );
        $elsewhere = self::delivered(str_replace(self::ACTOR . '#follows/1', 'https://other.example/1', self::FOLLOW));
        self::assertSame('impersonated', self::refusal(
            static fn() => $inbox->check(self::received($elsewhere), self::clock())->verify(self::owned()),
        ));
        // A signature of the right length that is another's is forged, not malformed.
        $forged = self::received(self::delivered(), static function (string $value): string {
            $at = strpos($value, 'signature="');
            self::assertNotFalse($at);
            $at += \strlen('signature="');

            return substr_replace($value, $value[$at] === 'A' ? 'B' : 'A', $at, 1);
        });
        self::assertSame(
            'forged',
            self::refusal(static fn() => $inbox->check($forged, self::clock())->verify(self::owned())),
        );
    }

    public function testAnInboxTakesADeliveryDatedAsLongAgoAsItsWindowToTheMillisecond(): void
    {
        $delivery = self::received(self::delivered());
        $inbox = new Inbox('inbox.example');
        $at = static fn(string $moment): StoppedClock => new StoppedClock(new DateTimeImmutable($moment));
        self::assertSame(self::KEY, $inbox->check($delivery, $at('2027-01-15T08:05:00.000999Z'))->keyId());
        self::assertSame(
            'stale',
            self::refusal(static fn() => $inbox->check($delivery, $at('2027-01-15T08:05:00.001Z'))),
        );
        self::assertSame(
            'stale',
            self::refusal(static fn() => $inbox->check($delivery, $at('2027-01-15T08:05:00.001999Z'))),
        );
    }

    public function testAnInboxReadsTheNamesItDemandsAndItsHostInAnyCaseAndSpace(): void
    {
        $delivery = self::received(self::delivered());
        $inbox = new Inbox('inbox.example');
        self::assertSame(
            self::KEY,
            $inbox->covering(['(Request-Target)', 'HOST', 'Date'])->check($delivery, self::clock())->keyId(),
        );
        $spaced = new Delivery(
            $delivery->method,
            $delivery->path,
            array_map(
                static fn(array $header): array => $header[0] === 'Host' ? ['Host', " inbox.example\t"] : $header,
                $delivery->headers,
            ),
            $delivery->body,
        );
        self::assertSame(self::KEY, $inbox->check($spaced, self::clock())->keyId());
    }

    public function testAnInboxRefusesADeliveryWhoseSignedValuesCannotBeSignedBeforeAnyKeyIsFetched(): void
    {
        $inbox = new Inbox('inbox.example');
        $body = '{}';
        $signature = 'keyId="' . self::KEY
            . '",algorithm="hs2019",headers="(request-target) host date x-a digest",signature="AAEC"';
        $headers = [
            ['Host', 'inbox.example'],
            ['Date', 'Fri, 15 Jan 2027 08:00:00 GMT'],
            ['X-A', "a\nb"],
            ['Signature', $signature],
        ];
        $digested = [...$headers, ['Digest', 'SHA-256=' . base64_encode(hash('sha256', $body, true))]];
        self::assertSame(
            'broken',
            self::refusal(
                static fn() => $inbox->check(new Delivery('POST', '/inbox', $digested, $body), self::clock()),
            ),
        );
        // A body with no digest at all is refused for that, before any value is read.
        self::assertSame(
            'missing',
            self::refusal(static fn() => $inbox->check(new Delivery('POST', '/inbox', $headers, $body), self::clock())),
        );
    }

    public function testAnEcdsaSignatureIsVerifiedOnlyWithAP256Key(): void
    {
        $made = openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_EC, 'curve_name' => 'prime256v1']);
        self::assertInstanceOf(OpenSSLAsymmetricKey::class, $made);
        self::assertTrue(openssl_pkey_export($made, $private));
        self::assertIsString($private);
        $details = openssl_pkey_get_details($made);
        self::assertIsArray($details);
        self::assertIsString($details['key']);
        $p256 = new Owned(self::KEY, self::ACTOR, PublicKey::fromPem($details['key']));
        $request = Outbox::sign(
            Outbox::delivery('https://inbox.example/inbox', self::FOLLOW, new Ids(), 'tester/1.0'),
            self::KEY,
            SigningKey::fromPem(Secret::of($private)),
            self::clock(),
        );
        $named = static fn(string $algorithm): Delivery => self::received(
            $request,
            static fn(string $value): string => str_replace('hs2019', $algorithm, $value),
        );
        $inbox = new Inbox('inbox.example');
        self::assertSame(self::ACTOR, $inbox->check($named('ecdsa-sha256'), self::clock())->verify($p256)->actor);
        self::assertSame(
            'algorithm',
            self::refusal(static fn() => $inbox->check($named('rsa-sha256'), self::clock())->verify($p256)),
        );
        $ed25519 = self::received(
            self::delivered(),
            static fn(string $value): string => str_replace('hs2019', 'ecdsa-sha256', $value),
        );
        self::assertSame(
            'algorithm',
            self::refusal(static fn() => $inbox->check($ed25519, self::clock())->verify(self::owned())),
        );
    }

    public function testAFetchIsSignedWithNoDigestAndARequestThatNamesNoIdIsNotSigned(): void
    {
        $get = new Request('GET', 'https://social.example:8443/users/bo', mostBytes: 1);
        $signed = Outbox::sign($get, self::KEY, self::key(), self::clock());
        self::assertNull($signed->header('digest'));
        self::assertStringContainsString(
            'headers="(request-target) host date"',
            $signed->header('signature')?->expose() ?? '',
        );
        $untyped = new Request('POST', 'https://social.example/inbox', [], "\x01", 1);
        self::assertStringContainsString(
            'headers="(request-target) host date digest"',
            Outbox::sign($untyped, self::KEY, self::key(), self::clock())->header('signature')?->expose() ?? '',
        );
        $other = Outbox::sign(
            new Request('POST', 'foo://Social.Example:8443/in/../inbox', [], "\x01", 1),
            self::KEY,
            self::key(),
            self::clock(),
        );
        self::assertStringContainsString(
            'headers="(request-target) host date digest"',
            $other->header('signature')?->expose() ?? '',
        );
        self::assertSame('foo://Social.Example:8443/in/../inbox', $other->url->expose());
        foreach (['mailto:ana@social.example', 'not a url', 'foo:///inbox'] as $url) {
            self::assertSame('bad_id', self::refusal(
                static fn() => Outbox::sign(
                    new Request('POST', $url, [], '', 1),
                    self::KEY,
                    self::key(),
                    self::clock(),
                ),
            ));
        }
        self::assertSame(
            'bad_id',
            self::refusal(static fn() => Outbox::delivery('http://inbox.example/inbox', '{}', new Ids(), 'a')),
        );
        self::assertSame(new Rules()->limits->mostBytes(), Fetch::request(self::ACTOR, new Rules(), 'a')->mostBytes);
        self::assertSame(
            Outbox::MOST_ANSWER_BYTES,
            Outbox::delivery('https://inbox.example/inbox', '{}', new Ids(), 'a')->mostBytes,
        );
    }

    /** @param list<array{string, string}> $headers */
    private static function answer(int $status, array $headers = []): Outcome
    {
        return Outbox::outcome(new Response($status, $headers, ''));
    }

    public function testAnInboxsAnswerSaysWhetherToDeliverAgainAndAfterHowLong(): void
    {
        self::assertEquals(Outcome::delivered(), self::answer(202));
        self::assertEquals(Outcome::gone(), self::answer(410));
        self::assertEquals(Outcome::later(null), self::answer(599));
        self::assertEquals(Outcome::refused(404), self::answer(404));
        self::assertEquals(Outcome::later(null), self::answer(429, [['Retry-After', str_repeat('1', 65)]]));
        self::assertEquals(Outcome::later(null), self::answer(429, [['Retry-After', str_repeat('1', 25)]]));
        self::assertEquals(
            Outcome::later(1111111111111111111.0),
            self::answer(429, [['Retry-After', str_repeat('1', 19)]]),
        );
        self::assertEquals(Outcome::later(120.0), self::answer(503, [['retry-after', '120']]));
    }

    public function testADocumentIsTakenFromAnAnswerOnlyWhereItSucceededAsActivityPubJsonWhole(): void
    {
        $typed = [['Content-Type', 'application/activity+json']];
        self::assertSame('{}', Fetch::answered(new Response(200, $typed, '{}')));
        try {
            Fetch::answered(new Response(410, $typed, '{}'));
            self::fail('taken');
        } catch (ActivityPubError $refused) {
            self::assertSame(['status', 410], [$refused->kind, $refused->status]);
            self::assertStringContainsString('(410)', $refused->getMessage());
        }
        self::assertSame(
            'not_activity_json',
            self::refusal(static fn() => Fetch::answered(new Response(200, [], '{}'))),
        );
        self::assertSame('too_large', self::refusal(static fn() => Fetch::answered(new Response(200, $typed, null))));
    }
}
