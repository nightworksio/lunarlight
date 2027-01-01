<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use ArgumentCountError;
use DateTimeImmutable;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\Failure;
use Lunarlight\Crypto\Jwk;
use Lunarlight\Crypto\Limits;
use Lunarlight\Http\Headers;
use Lunarlight\Http\Method;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\OAuth\AccessTokens;
use Lunarlight\OAuth\Assertion;
use Lunarlight\OAuth\Authorization;
use Lunarlight\OAuth\BearerChallenge;
use Lunarlight\OAuth\BearerFault;
use Lunarlight\OAuth\Client;
use Lunarlight\OAuth\Device;
use Lunarlight\OAuth\DeviceAuthorization;
use Lunarlight\OAuth\Encoding;
use Lunarlight\OAuth\Grant;
use Lunarlight\OAuth\Held;
use Lunarlight\OAuth\Introspector;
use Lunarlight\OAuth\Metadata;
use Lunarlight\OAuth\OAuthError;
use Lunarlight\OAuth\Polling;
use Lunarlight\OAuth\ProtectedResource;
use Lunarlight\OAuth\ProviderKeys;
use Lunarlight\OAuth\ProviderMetadata;
use Lunarlight\OAuth\Reason;
use Lunarlight\OAuth\Refused;
use Lunarlight\OAuth\RefusedKind;
use Lunarlight\OAuth\Revocation;
use Lunarlight\OAuth\State;
use Lunarlight\OAuth\Token;
use Lunarlight\OAuth\TokenForm;
use Lunarlight\OAuth\TokenType;
use Lunarlight\OAuth\Vendors\Forge;
use Lunarlight\OAuth\Vendors\Instance;
use Lunarlight\OAuth\Vendors\Tenant;
use Lunarlight\OAuth\Verifier;
use Lunarlight\OAuth\WellKnown;
use Lunarlight\Problem\Code;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Files;
use Lunarlight\Tests\Support\Handed;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Tests\Support\Said;
use Lunarlight\Tests\Support\Scripted;
use Lunarlight\Tests\Support\Tables;
use Lunarlight\Tests\Support\Vector;
use PHPUnit\Framework\TestCase;
use Random\Randomizer;
use ReflectionClass;
use ReflectionMethod;
use RuntimeException;
use stdClass;
use TypeError;
use ValueError;

/**
 * The classes of `Lunarlight\OAuth\` as an application meets them, beside what the vectors hold:
 * the crate's constants, what each setting of a request, a provider's keys and an introspector
 * changes, what becomes of a sender that throws or answers no response, and how a refusal is told.
 */
final class OAuthClassesTest extends TestCase
{
    /** The issuer the keys and the tokens here are of. */
    private const string ISSUER = 'https://id.example';

    /** Where its keys are. */
    private const string KEYS = 'https://id.example/keys';

    /** Where the issuer is asked after an opaque token. */
    private const string INTROSPECTED = 'https://id.example/introspect';

    /** An endpoint of plain `http` on a host of another machine. */
    private const string PLAIN = 'http://id.example/token';

    /** RFC 8037's Ed25519 key, published as `one`, as the keys of `vectors/oauth/keys/` are. */
    private const string KEY = '{"kty":"OKP","crv":"Ed25519","kid":"%s",'
        . '"x":"11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo"}';

    public function testTheConstantsAreTheCrates(): void
    {
        $crate = Tables::of('oauth');
        self::assertSame(
            [
                $crate['MOST_ANSWER_BYTES'], $crate['DRAWN_BYTES'], $crate['MOST_VERIFIER_CHARS'],
                $crate['MOST_STATE_CHARS'], $crate['MOST_CALLBACK_BYTES'], $crate['MOST_CALLBACK_FIELDS'],
                $crate['HELD_MARGIN'], $crate['HELD_LONGEST'], $crate['INTERVAL'], $crate['SLOWER'],
                $crate['SHORTEST'], $crate['KEYS_LEAST'], $crate['KEYS_MOST'], $crate['KEYS_LAST'],
                $crate['KEYS_BETWEEN'], $crate['ACCESS_LEEWAY'], $crate['INTROSPECTED_LEEWAY'],
                $crate['INTROSPECTED_KEEP'], $crate['INTROSPECTED_LONGEST'], $crate['INTROSPECTED_MOST_KEPT'],
                $crate['INTROSPECTED_REFUSED'], $crate['INTROSPECTED_MOST_REFUSED'],
                $crate['METADATA_LEAST'], $crate['METADATA_MOST'], $crate['METADATA_LAST'],
                $crate['METADATA_BETWEEN'],
            ],
            [
                Grant::MOST_ANSWER_BYTES, Verifier::DRAWN_BYTES, Verifier::MOST_VERIFIER_CHARS,
                State::MOST_STATE_CHARS, Authorization::MOST_CALLBACK_BYTES, Authorization::MOST_CALLBACK_FIELDS,
                Held::MARGIN, Held::LONGEST, Device::INTERVAL, Polling::SLOWER,
                Polling::SHORTEST, ProviderKeys::LEAST, ProviderKeys::MOST, ProviderKeys::LAST,
                ProviderKeys::BETWEEN, AccessTokens::LEEWAY, Introspector::LEEWAY,
                Introspector::KEEP, Introspector::LONGEST, Introspector::MOST_KEPT,
                Introspector::REFUSED, Introspector::MOST_REFUSED,
                ProviderMetadata::LEAST, ProviderMetadata::MOST, ProviderMetadata::LAST,
                ProviderMetadata::BETWEEN,
            ],
        );
        // Read as the extension registers them, where an analysis would read the stub's.
        $types = array_keys(new ReflectionClass(TokenType::class)->getConstants());
        sort($types);
        self::assertSame(['ACCESS_TOKEN', 'ID_TOKEN', 'JWT', 'REFRESH_TOKEN', 'SAML1', 'SAML2'], $types);
    }

    /** Each request a client writes is held to `https`, but where it is asked to allow plain `http`. */
    public function testPlainHttpIsWrittenOnlyWhereItIsAllowed(): void
    {
        $client = Client::public('app');
        $posted = [
            'a grant' => Grant::clientCredentials(),
            'a device authorization' => new DeviceAuthorization(),
            'a revocation' => new Revocation(Secret::of('rt-1')),
        ];
        foreach ($posted as $what => $made) {
            self::assertSame(self::PLAIN, $made->allowingHttp()->request(self::PLAIN, $client)->url()->expose(), $what);
            $refused = Printing::thrown(static fn(): mixed => $made->request(self::PLAIN, $client));
            self::assertInstanceOf(OAuthError::class, $refused, $what);
            self::assertSame(Reason::BadUrl, $refused->reason, $what);
        }
    }

    /** A form is written as the URL Standard writes one, or in RFC 3986's unreserved characters. */
    public function testAFormIsWrittenInTheEncodingItIsGiven(): void
    {
        $client = Client::public('app');
        $endpoint = 'https://id.example/token';
        $posted = [
            'a grant' => Grant::clientCredentials()->scope('a b'),
            'a device authorization' => new DeviceAuthorization()->scope('a b'),
            'a revocation' => new Revocation(Secret::of('rt-1'))->with('scope', 'a b'),
        ];
        foreach ($posted as $what => $made) {
            $form = $made->encoding(Encoding::Form)->request($endpoint, $client)->payload()->expose();
            $unreserved = $made->encoding(Encoding::Unreserved)->request($endpoint, $client)->payload()->expose();
            self::assertStringContainsString('scope=a+b', $form, $what);
            self::assertStringContainsString('scope=a%20b', $unreserved, $what);
            self::assertSame($form, $made->request($endpoint, $client)->payload()->expose(), $what);
        }
    }

    /** A sender's answer that is no response is the caller's mistake, and no refusal of the crate's. */
    public function testASenderThatAnswersNoResponseIsATypeError(): void
    {
        $refused = Printing::thrown(static fn(): mixed => self::keys()->key(
            static fn(Request $request): stdClass => new stdClass(),
            self::eddsa(),
            'one',
            self::at(0),
        ));
        self::assertSame(
            [TypeError::class, 'a sender answers an Http\\Response'],
            [$refused::class, $refused->getMessage()],
        );
    }

    /** What a sender threw is nothing answered, with what it threw before the refusal. */
    public function testASenderThatThrowsIsNothingAnsweredWithWhatItThrewBefore(): void
    {
        $thrown = new RuntimeException('down');
        $refused = Printing::thrown(static fn(): mixed => self::keys()->key(
            static fn(Request $request): never => throw $thrown,
            self::eddsa(),
            'one',
            self::at(0),
        ));
        self::assertInstanceOf(OAuthError::class, $refused);
        self::assertSame([Reason::Unanswered, $thrown], [$refused->reason, $refused->getPrevious()]);
    }

    /**
     * What a sender threw is taken, so a check that goes on without its answer ends as it would
     * have: a set that is kept is used where it cannot be fetched again, and nothing is thrown.
     */
    public function testWhatASenderThrewIsTakenWhereTheCheckGoesOnWithoutIt(): void
    {
        $keys = self::keys();
        $keys->key(self::answering(600, 'one'), self::eddsa(), 'one', self::at(0));
        $failing = Scripted::answering(Method::Get, self::KEYS, null);
        $kept = $keys->key($failing, self::eddsa(), 'one', self::at(600));
        self::assertTrue($failing->asked());
        self::assertSame('one', $kept->only()?->id());
    }

    /** A callable is asked for before anything is sent through it. */
    public function testASenderIsACallable(): void
    {
        // Handed through reflection, as no call written out may hand a text where a callable goes.
        $key = new ReflectionMethod(ProviderKeys::class, 'key');
        $refused = Printing::thrown(
            static fn(): mixed => $key->invoke(self::keys(), 'no-such-function', self::eddsa()),
        );
        self::assertSame(
            [TypeError::class, 'a callable that sends a Request was expected'],
            [$refused::class, $refused->getMessage()],
        );
    }

    /** A set is kept for `least` seconds at least, whatever its answer says. */
    public function testASetIsKeptForTheLeastItIsGiven(): void
    {
        self::assertSame([true, true], self::asked(self::keys()->least(60), [[0, 10], [60, 10]]));
        self::assertSame([true, false], self::asked(self::keys(), [[0, 10], [60, 10]]));
    }

    /** A set is kept for `most` seconds at most, whatever its answer says. */
    public function testASetIsKeptForTheMostItIsGiven(): void
    {
        self::assertSame([true, true], self::asked(self::keys()->least(10)->most(60), [[0, 600], [60, 600]]));
        self::assertSame([true, false], self::asked(self::keys()->least(10), [[0, 600], [60, 600]]));
    }

    /** A set is used no longer than `last` seconds past its time, and asked for again. */
    public function testASetIsUsedForTheLastItIsGiven(): void
    {
        self::assertSame([true, true], self::asked(self::keys()->last(60), [[0, 600], [60, 600]]));
        self::assertSame([true, false], self::asked(self::keys(), [[0, 600], [60, 600]]));
    }

    /** A key a set does not hold fetches it again, no sooner than `between` seconds after the last. */
    public function testAnUnknownKeyIsFetchedAgainNoSoonerThanBetween(): void
    {
        foreach ([[self::keys()->between(5), true], [self::keys(), false]] as [$keys, $again]) {
            $keys->key(self::answering(600, 'one'), self::eddsa(), 'one', self::at(0));
            $client = self::answering(600, 'one', 'two');
            try {
                self::assertSame('two', $keys->key($client, self::eddsa(), 'two', self::at(5))->only()?->id());
            } catch (OAuthError $error) {
                self::assertSame(Reason::UnknownKey, $error->reason);
            }
            self::assertSame($again, $client->asked());
        }
    }

    /** A set is read within the limits it is given. */
    public function testASetIsReadWithinItsLimits(): void
    {
        $refused = Printing::thrown(static fn(): mixed => self::keys()->limits(new Limits()->keys(1))->key(
            self::answering(600, 'one', 'two'),
            self::eddsa(),
            'one',
            self::at(0),
        ));
        self::assertInstanceOf(OAuthError::class, $refused);
        self::assertSame(Reason::TooLarge, $refused->reason);
        $found = self::keys()->key(self::answering(600, 'one', 'two'), self::eddsa(), 'one', self::at(0));
        self::assertSame('one', $found->only()?->id());
    }

    /** A token that starts as none of the issuer's does is refused, and nobody is asked after it. */
    public function testAnIntrospectorTakesTheTokensOfItsPrefixesAlone(): void
    {
        $client = self::introspecting('{"active":true,"sub":"u1"}');
        $prefixed = self::introspector()->prefix('tok_');
        $refused = Printing::thrown(static fn(): mixed => $prefixed->check($client, Secret::of('opaque'), self::at(0)));
        self::assertInstanceOf(Refused::class, $refused);
        self::assertSame([RefusedKind::Malformed, false], [$refused->reason, $client->asked()]);
        $taken = self::introspector()->prefix('op')->check($client, Secret::of('opaque'), self::at(0));
        self::assertSame(['u1', true], [$taken->subject(), $client->asked()]);
    }

    /** An answer is kept for `keep` seconds, and with none the issuer is asked each time. */
    public function testAnIntrospectorKeepsAnAnswerAsLongAsItIsTold(): void
    {
        foreach ([[self::introspector()->keep(0), true], [self::introspector(), false]] as [$api, $again]) {
            $api->check(self::introspecting('{"active":true}'), Secret::of('opaque'), self::at(0));
            $second = self::introspecting('{"active":true}');
            $api->check($second, Secret::of('opaque'), self::at(1));
            self::assertSame($again, $second->asked());
        }
    }

    /** An answer that refuses a token is kept for `keepRefused` seconds. */
    public function testAnIntrospectorKeepsARefusalAsLongAsItIsTold(): void
    {
        foreach ([[self::introspector()->keepRefused(0), true], [self::introspector(), false]] as [$api, $again]) {
            $refusedAt = static function (int $at) use ($api): Scripted {
                $client = self::introspecting('{"active":false}');
                $clock = self::at($at);
                $refused = Printing::thrown(static fn(): mixed => $api->check($client, Secret::of('opaque'), $clock));
                self::assertInstanceOf(Refused::class, $refused);
                self::assertSame(RefusedKind::Inactive, $refused->reason);

                return $client;
            };
            $refusedAt(0);
            self::assertSame($again, $refusedAt(1)->asked());
        }
    }

    /**
     * A token whose issuer's keys could not be had is not checked: its refusal names why, and has
     * the `OAuthError` that says so before it, and what the sender threw before that.
     */
    public function testATokenThatCouldNotBeCheckedSaysWhy(): void
    {
        $thrown = new RuntimeException('down');
        $api = new AccessTokens(self::keys(), 'https://api.example', [self::eddsa()]);
        $refused = Printing::thrown(static fn(): mixed => $api->check(
            static fn(Request $request): never => throw $thrown,
            Secret::of(self::token()),
            self::at(0),
        ));
        self::assertInstanceOf(Refused::class, $refused);
        self::assertSame([RefusedKind::Unchecked, null], [$refused->reason, $refused->fault]);
        self::assertSame(Reason::Unanswered, $refused->unchecked?->reason);
        $why = $refused->getPrevious();
        self::assertInstanceOf(OAuthError::class, $why);
        self::assertSame($thrown, $why->getPrevious());
    }

    /** A token that was taken grants its scopes, and one it lacks is challenged with `403`. */
    public function testATokenThatLacksAScopeIsChallengedAsForbidden(): void
    {
        $api = new AccessTokens(self::keys(), 'https://api.example', [self::eddsa()]);
        $token = $api->check(self::answering(600, 'one'), Secret::of(self::token()), self::at(0));
        self::assertSame(['notes:read', 'notes:write'], $token->scopes);
        $token->granted(['notes:read']);
        $refused = Printing::thrown(static function () use ($token): void {
            $token->granted(['notes:delete']);
        });
        self::assertInstanceOf(Refused::class, $refused);
        self::assertSame(
            [RefusedKind::InsufficientScope, BearerFault::InsufficientScope],
            [$refused->reason, $refused->fault],
        );
        self::assertSame(403, new BearerChallenge()->refused($refused)->status);
        self::assertSame(['id' => 'oauth.refused.insufficient_scope', 'arguments' => []], $refused->said());
        $code = Code::declare('ACME-1', 403, 'Not allowed', 'Ask for the scope.', 'https://acme.example/errors');
        self::assertSame($refused->getMessage(), $refused->explain($code)->detail());
    }

    /**
     * A form says where a token's scopes are, and a token gives each of its claims that is text by
     * name: RFC 9068's form reads them from `scope` unless it is told another claim.
     */
    public function testAFormSaysWhereTheScopesAreAndATokenGivesItsClaims(): void
    {
        $api = new AccessTokens(self::keys(), 'https://api.example', [self::eddsa()], TokenForm::rfc9068());
        $token = $api->check(self::answering(600, 'one'), Secret::of(self::token()), self::at(0));
        self::assertSame(['notes:read', 'notes:write'], $token->scopes);
        self::assertSame(['app', 'u1', null, null], [
            $token->claim('client_id'), $token->claim('sub'), $token->claim('exp'), $token->claim('nonce'),
        ]);
        $elsewhere = TokenForm::rfc9068()->scopesIn('scp');
        $api = new AccessTokens(self::keys(), 'https://api.example', [self::eddsa()], $elsewhere);
        self::assertSame([], $api->check(self::answering(600, 'one'), Secret::of(self::token()), self::at(0))->scopes);
    }

    /**
     * Each issuer is named in the order it was given, written as its own form has it, and a form
     * that cannot tell an access token from an ID token is refused for the issuer it is given for.
     */
    public function testEachIssuerIsWrittenAsItsFormHasIt(): void
    {
        $api = new AccessTokens(self::keys(), 'https://api.example', [self::eddsa()]);
        $other = self::keysOf('https://other.example');
        $both = $api->withIssuer($other, TokenForm::rfc9068()->scopesIn('scp'));
        self::assertSame([self::ISSUER, 'https://other.example'], $both->issuers);
        self::assertSame([self::ISSUER], $api->issuers);
        $refused = Printing::thrown(static fn(): mixed => $api->withIssuer($other, TokenForm::plain('azp')));
        self::assertInstanceOf(OAuthError::class, $refused);
        self::assertSame(Reason::BadSetting, $refused->reason);
    }

    /** A key that does not sign under the algorithm asked for says why, as the signer said it. */
    public function testAnAssertionItsKeyDoesNotSignSaysWhy(): void
    {
        $key = Vector::read(Files::repository('vectors/oauth/assertion/private-key-jwt-eddsa.json'))->input->any('key');
        $signer = Jwk::read(json_encode($key, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES))->signing();
        self::assertNotNull($signer);
        $assertion = new Assertion('app', 'app', 'https://id.example/token', new DateTimeImmutable('@0'), 60);
        $hmac = Algorithm::fromJws('HS256') ?? throw new RuntimeException('HS256 is a JWS algorithm');
        $refused = Printing::thrown(static fn(): mixed => $assertion->sign($hmac, $signer));
        self::assertInstanceOf(OAuthError::class, $refused);
        self::assertSame(
            [Reason::Unsigned, Reason::Unsigned, Failure::WrongKey],
            [$refused->reason, $refused->reason(), $refused->failure],
        );
    }

    /** A token held until an instant is sent until then and not at it, and is let go when forgotten. */
    public function testAHeldTokenIsSentUntilItsInstantAndUntilItIsForgotten(): void
    {
        $held = new Held();
        $held->keepUntil(Secret::of('at-1'), new DateTimeImmutable('@100'));
        self::assertSame('at-1', $held->currentAt(new DateTimeImmutable('@99'))?->expose());
        self::assertNull($held->currentAt(new DateTimeImmutable('@100')));
        $held->forget();
        self::assertNull($held->currentAt(new DateTimeImmutable('@99')));
    }

    /** A device's grant presents its code, and its polling starts at the interval it was given. */
    public function testADeviceGivesItsGrantAndItsPolling(): void
    {
        $device = Device::read(new Response(200, null, (string) json_encode([
            'device_code' => 'dc-1', 'user_code' => 'UC-1', 'verification_uri' => 'https://id.example/device',
            'expires_in' => 600, 'interval' => 7,
        ], JSON_UNESCAPED_SLASHES)));
        $form = $device->grant()->request('https://id.example/token', Client::public('tv'))->payload()->expose();
        self::assertStringContainsString('&device_code=dc-1&', $form);
        self::assertSame(7, $device->polling()->interval);
    }

    /** What each object was made of is given back as it was given. */
    public function testWhatAnObjectIsOfIsGivenBack(): void
    {
        self::assertSame(['app', null], [Client::public('app')->id, Client::unnamed()->id]);
        self::assertSame(self::ISSUER, self::keys()->issuer);
        self::assertSame('common', new Tenant('common')->text);
        foreach (Forge::cases() as $forge) {
            self::assertSame($forge, Instance::public($forge)->forge);
        }
        $metadata = Metadata::read(new Response(200, null, (string) json_encode([
            'issuer' => self::ISSUER, 'authorization_endpoint' => self::ISSUER . '/authorize', 'jwks_uri' => self::KEYS,
        ], JSON_UNESCAPED_SLASHES)), self::ISSUER);
        self::assertSame(
            [self::ISSUER . '/authorize', self::KEYS],
            [$metadata->authorizationEndpoint, $metadata->jwksUri],
        );
    }

    /** An API's metadata is asked for where RFC 9728 places it, and plain `http` only where it is allowed. */
    public function testAnApisMetadataIsAskedForWhereItIsPublished(): void
    {
        self::assertSame(
            'https://api.example/.well-known/oauth-protected-resource',
            ProtectedResource::request('https://api.example')->url()->expose(),
        );
        self::assertSame(
            'http://api.example/.well-known/oauth-protected-resource/notes',
            ProtectedResource::requestAllowingHttp('http://api.example/notes')->url()->expose(),
        );
        foreach ([
            static fn(): mixed => ProtectedResource::request('http://api.example'),
            static fn(): mixed => ProtectedResource::requestAllowingHttp('api.example'),
        ] as $call) {
            $refused = Printing::thrown($call);
            self::assertInstanceOf(OAuthError::class, $refused);
            self::assertSame(Reason::BadUrl, $refused->reason);
        }
    }

    /**
     * A request whose client's secret may not be sent where it goes is not handed to the sender: the
     * token is not checked, as nothing answered.
     */
    public function testARequestThatCannotBeSentIsNotHandedToTheSender(): void
    {
        $bound = Client::basic('notes-api', Secret::of('s3cr3t')->onlyTo(['other.example']));
        $client = self::introspecting('{"active":true}');
        $api = new Introspector(self::INTROSPECTED, $bound);
        $refused = Printing::thrown(static fn(): mixed => $api->check($client, Secret::of('opaque'), self::at(0)));
        self::assertInstanceOf(Refused::class, $refused);
        self::assertSame(RefusedKind::Unchecked, $refused->reason);
        self::assertSame(Reason::Unanswered, $refused->unchecked?->reason);
        self::assertFalse($client->asked());
    }

    /** A verifier and a state are drawn from the randomizer they are handed, or refused for its throw. */
    public function testAVerifierAndAStateAreDrawnFromTheirRandomizer(): void
    {
        $bytes = str_repeat("\x01", Verifier::DRAWN_BYTES);
        $drawn = Verifier::drawn(new Randomizer(new Handed($bytes)));
        self::assertSame(Verifier::fromBytes($bytes)->secret()->expose(), $drawn->secret()->expose());
        self::assertSame(
            State::fromBytes($bytes)->secret()->expose(),
            State::drawn(new Randomizer(new Handed($bytes)))->secret()->expose(),
        );
        $refused = Printing::thrown(static fn(): mixed => State::drawn(new Randomizer(new Handed(''))));
        self::assertInstanceOf(OAuthError::class, $refused);
        self::assertSame(Reason::Unrandom, $refused->reason);
        self::assertNotNull($refused->getPrevious());
        $short = Printing::thrown(static fn(): mixed => Verifier::fromBytes('short'));
        self::assertInstanceOf(ValueError::class, $short);
    }

    /**
     * A refusal names what the service named it by, and is explained as the crate explains it: in
     * the sentences of its reason alone, with no detail, as the crate explains every refusal of a
     * token that could not be had.
     */
    public function testARefusalNamesItsCodeAndItsWait(): void
    {
        $limited = new Response(429, Headers::received([['Retry-After', '2']]), '{"error":"slow_down"}');
        $refused = Printing::thrown(static fn(): mixed => Token::read($limited));
        self::assertInstanceOf(OAuthError::class, $refused);
        self::assertSame(
            [Reason::RateLimited, 'rate_limited', 429, 2000, null],
            [$refused->reason, $refused->kind(), $refused->status, $refused->retryAfter, $refused->fault],
        );
        self::assertSame("the service's rate limit was reached, status 429, for 2s", $refused->getMessage());
        $said = $refused->said();
        self::assertSame(['oauth.part.wait', 'oauth.part.status', 'oauth.reason.rate_limited'], Said::ids($said));
        $written = json_encode($said, JSON_THROW_ON_ERROR);
        self::assertStringNotContainsString('slow_down', $written, 'the code the service named it by is private');
        $code = Code::declare('ACME-2', 503, 'Busy', 'Ask again later.', 'https://acme.example/errors');
        $problem = $refused->explain($code);
        self::assertSame(
            ['The rate limit of the OAuth service was reached.', 'No token was given this time.', null],
            [$problem->what, $problem->means, $problem->detail()],
        );
        $busy = new Response(503, Headers::received([]), '');
        $refused = Printing::thrown(static fn(): mixed => Token::read($busy));
        self::assertInstanceOf(OAuthError::class, $refused);
        self::assertSame(
            [Reason::Busy, 'busy', 503, null],
            [$refused->reason, $refused->kind(), $refused->status, $refused->retryAfter],
        );
    }

    /** Where a service's metadata is, as each specification places it. */
    public function testWhereMetadataIsPublished(): void
    {
        self::assertSame(
            'https://id.example/.well-known/openid-configuration',
            WellKnown::OpenIdConfiguration->url('https://id.example'),
        );
        $request = WellKnown::OAuthAuthorizationServer->requestAllowingHttp('http://id.example/tenant');
        self::assertSame(
            [Method::Get, 'http://id.example/.well-known/oauth-authorization-server/tenant'],
            [$request->method, $request->url()->expose()],
        );
        $secured = WellKnown::OpenIdConfiguration->request(self::ISSUER);
        self::assertSame(
            [Method::Get, self::ISSUER . '/.well-known/openid-configuration', Grant::MOST_ANSWER_BYTES],
            [$secured->method, $secured->url()->expose(), $secured->most],
        );
        // Handed through reflection, as no call written out may leave the issuer out.
        $url = new ReflectionMethod(WellKnown::OpenIdConfiguration, 'url');
        $none = Printing::thrown(static fn(): mixed => $url->invoke(WellKnown::OpenIdConfiguration));
        self::assertInstanceOf(ArgumentCountError::class, $none);
        $refused = Printing::thrown(static fn(): mixed => WellKnown::OpenIdConfiguration->url('http://id.example'));
        self::assertInstanceOf(OAuthError::class, $refused);
        self::assertSame(Reason::BadUrl, $refused->reason);
    }

    /** An issuer's metadata is fetched from where it publishes it, and kept while it is down. */
    public function testAnIssuersMetadataIsKept(): void
    {
        $kept = new ProviderMetadata(self::ISSUER);
        $url = self::ISSUER . '/.well-known/openid-configuration';
        self::assertSame([self::ISSUER, $url], [$kept->issuer, $kept->url]);
        $server = new ProviderMetadata(self::ISSUER, WellKnown::OAuthAuthorizationServer);
        self::assertSame(self::ISSUER . '/.well-known/oauth-authorization-server', $server->url);
        $document = json_encode(
            ['issuer' => self::ISSUER, 'token_endpoint' => self::ISSUER . '/token'],
            JSON_UNESCAPED_SLASHES,
        );
        $answered = Scripted::answering(Method::Get, $kept->url, new Response(
            200,
            Headers::received([['Cache-Control', 'max-age=300']]),
            (string) $document,
        ));
        self::assertSame(self::ISSUER . '/token', $kept->metadata($answered, self::at(0))->tokenEndpoint);
        // Due, and the issuer down: the kept one is given.
        $down = Scripted::answering(Method::Get, $kept->url, null);
        self::assertSame(self::ISSUER . '/token', $kept->metadata($down, self::at(300))->tokenEndpoint);
        self::assertTrue($down->asked());
        $refused = Printing::thrown(static fn(): mixed => new ProviderMetadata('http://id.example'));
        self::assertInstanceOf(OAuthError::class, $refused);
        self::assertSame(Reason::BadUrl, $refused->reason);
    }

    /** A value that is no argument of its kind is refused before anything is made of it. */
    public function testWhatIsNoArgumentIsRefused(): void
    {
        foreach ([
            static fn(): mixed => new Polling(-1),
            static fn(): mixed => new Held(-1),
            static fn(): mixed => Grant::clientCredentials()->within(-1),
            static fn(): mixed => self::keys()->least(-1),
            static fn(): mixed => new ProviderMetadata(self::ISSUER)->between(-1),
            static fn(): mixed => self::introspector()->keep(-1),
            static fn(): mixed => Grant::refresh(Secret::of("\xFF")),
        ] as $call) {
            self::assertInstanceOf(ValueError::class, Printing::thrown($call));
        }
    }

    /** The keys of {@see self::ISSUER}, at {@see self::KEYS}. */
    private static function keys(): ProviderKeys
    {
        return self::keysOf(self::ISSUER);
    }

    /** The keys of `issuer`, at `/keys` below it. */
    private static function keysOf(string $issuer): ProviderKeys
    {
        $document = json_encode(['issuer' => $issuer, 'jwks_uri' => "{$issuer}/keys"], JSON_UNESCAPED_SLASHES);

        return new ProviderKeys(Metadata::read(new Response(200, null, (string) $document), $issuer));
    }

    private static function eddsa(): Algorithm
    {
        return Algorithm::fromJws('EdDSA') ?? throw new RuntimeException('EdDSA is a JWS algorithm');
    }

    /** A clock that stands still `seconds` after the start of 2026. */
    private static function at(int $seconds): StoppedClock
    {
        return new StoppedClock(new DateTimeImmutable('@' . (1767225600 + $seconds)));
    }

    /** A provider that answers its keys `ids` once, kept for `maxAge` seconds. */
    private static function answering(int $maxAge, string ...$ids): Scripted
    {
        $keys = implode(',', array_map(static fn(string $id): string => \sprintf(self::KEY, $id), $ids));

        return Scripted::answering(Method::Get, self::KEYS, new Response(
            200,
            Headers::received([['Cache-Control', "max-age={$maxAge}"]]),
            "{\"keys\":[{$keys}]}",
        ));
    }

    /**
     * For each step, the second it is at and the `max-age` the provider answers, whether the
     * provider was asked for the key `one`.
     *
     * @param list<array{int, int}> $steps
     * @return list<bool>
     */
    private static function asked(ProviderKeys $keys, array $steps): array
    {
        $asked = [];
        foreach ($steps as [$at, $maxAge]) {
            $client = self::answering($maxAge, 'one');
            $keys->key($client, self::eddsa(), 'one', self::at($at));
            $asked[] = $client->asked();
        }

        return $asked;
    }

    private static function introspector(): Introspector
    {
        return new Introspector(self::INTROSPECTED, Client::basic('notes-api', Secret::of('s3cr3t')));
    }

    /** An issuer that answers `said` once to the introspection of a token. */
    private static function introspecting(string $said): Scripted
    {
        return Scripted::answering(Method::Post, self::INTROSPECTED, new Response(200, null, $said));
    }

    /** RFC 8037's key's access token for `https://api.example`, as `vectors/oauth/access/taken/` holds it. */
    private static function token(): string
    {
        return Vector::read(Files::repository('vectors/oauth/access/taken/eddsa.json'))->input->text('token');
    }
}
