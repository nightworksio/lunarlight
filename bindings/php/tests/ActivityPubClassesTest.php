<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use InvalidArgumentException;
use Lunarlight\ActivityPub\Activity;
use Lunarlight\ActivityPub\ActivityPubError;
use Lunarlight\ActivityPub\Actor;
use Lunarlight\ActivityPub\Claimed;
use Lunarlight\ActivityPub\Context;
use Lunarlight\ActivityPub\Document;
use Lunarlight\ActivityPub\Ids;
use Lunarlight\ActivityPub\Inbox;
use Lunarlight\ActivityPub\Key;
use Lunarlight\ActivityPub\Limits;
use Lunarlight\ActivityPub\Media;
use Lunarlight\ActivityPub\NodeInfo\Located;
use Lunarlight\ActivityPub\NodeInfo\NodeInfo;
use Lunarlight\ActivityPub\NodeInfo\Software;
use Lunarlight\ActivityPub\NodeInfo\Usage;
use Lunarlight\ActivityPub\Outbox;
use Lunarlight\ActivityPub\OutcomeKind;
use Lunarlight\ActivityPub\Owned;
use Lunarlight\ActivityPub\Reason;
use Lunarlight\ActivityPub\Rules;
use Lunarlight\ActivityPub\WebFinger\Account;
use Lunarlight\ActivityPub\WebFinger\Asked;
use Lunarlight\ActivityPub\WebFinger\Jrd;
use Lunarlight\ActivityPub\WebFinger\Link;
use Lunarlight\ActivityPub\WebFinger\Resource;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Crypto\KeyKind;
use Lunarlight\Crypto\PublicKey;
use Lunarlight\Http\Headers;
use Lunarlight\Http\MediaReading;
use Lunarlight\Http\Method;
use Lunarlight\Http\Response;
use Lunarlight\Problem\Code;
use Lunarlight\Tests\Support\Federated;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Tests\Support\Said;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use TypeError;
use ValueError;

/**
 * The extension's activitypub classes beyond what the vectors ask: the constants, each value the
 * rules, an actor, a key, a delivery and WebFinger and NodeInfo hold, a delivery signed and
 * verified whole, what a refusal says of why, and what is no argument at all.
 */
final class ActivityPubClassesTest extends TestCase
{
    /** A key's own document, which names Ana as its owner. */
    private const string KEY_DOCUMENT = '{"@context":"https://www.w3.org/ns/activitystreams",'
        . '"id":"https://social.example/keys/1","type":"Key","owner":"https://social.example/users/ana",'
        . '"publicKeyPem":"-----BEGIN PUBLIC KEY-----\nMCowBQYDK2VwAyEA11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo='
        . '\n-----END PUBLIC KEY-----\n"}';

    /** A type a server writes for an ActivityPub document, its profile unquoted, which is read leniently alone. */
    private const string UNQUOTED = 'application/ld+json; profile=https://www.w3.org/ns/activitystreams';

    /** The owner's document that lists that key. */
    private const string LISTING = '{"@context":"https://www.w3.org/ns/activitystreams",'
        . '"id":"https://social.example/users/ana","type":"Person","inbox":"https://social.example/users/ana/inbox",'
        . '"publicKey":[{"id":"https://social.example/keys/1","owner":"https://social.example/users/ana"}]}';

    public function testTheConstantsAreTheCrates(): void
    {
        $crate = Tables::of('activitypub');
        self::assertIsArray($crate['LIMITS']);
        self::assertSame(
            [
                $crate['LIMITS']['bytes'], $crate['LIMITS']['depth'], $crate['MOST_ANSWER_BYTES'],
                $crate['LABEL'], $crate['MOST_COUNT'], $crate['MOST_DIGEST'], $crate['MOST_RESOURCE'],
            ],
            [
                Limits::MOST_BYTES, Limits::MOST_DEPTH, Outbox::MOST_ANSWER_BYTES, Outbox::LABEL, Usage::MOST_COUNT,
                Inbox::MOST_DIGEST, Resource::MOST_BYTES,
            ],
        );
        self::assertSame(
            [
                'too_large', 'too_deep', 'not_json', 'repeated', 'not_object', 'context', 'missing', 'shape',
                'bad_id', 'misnamed', 'not_actor', 'no_key', 'bad_key', 'unconfirmed', 'no_inbox',
                'not_activity_json', 'status', 'misdirected', 'algorithm', 'digest_mismatch', 'digest_unknown',
                'digest_too_long', 'digest_malformed', 'forged', 'keyless', 'impersonated', 'signature',
                'bad_resource', 'no_actor', 'no_schema',
            ],
            array_column(Reason::cases(), 'value'),
        );
        self::assertSame(['required', 'assumed'], array_column(Context::cases(), 'value'));
        self::assertSame(['delivered', 'gone', 'later', 'refused'], array_column(OutcomeKind::cases(), 'value'));
        // Read as the extension registers them, where an analysis would read the stub's.
        self::assertSame(
            [
                'ACTIVITY_JSON' => 'application/activity+json',
                'LD_JSON' => 'application/ld+json; profile="https://www.w3.org/ns/activitystreams"',
                'JRD_JSON' => 'application/jrd+json',
                'STREAMS' => 'https://www.w3.org/ns/activitystreams',
                'STREAMS_HTTP' => 'http://www.w3.org/ns/activitystreams',
                'PUBLIC' => 'https://www.w3.org/ns/activitystreams#Public',
            ],
            new ReflectionClass(Media::class)->getConstants(),
        );
        self::assertSame(
            ['Application', 'Group', 'Organization', 'Person', 'Service'],
            Actor::types(),
        );
        self::assertSame(['2.2', '2.1', '2.0', '1.1', '1.0'], Located::versions());
        self::assertSame(
            [['WELL_KNOWN' => '/.well-known/nodeinfo'], '/.well-known/webfinger', ['SELF_REL' => 'self']],
            [
                new ReflectionClass(Located::class)->getConstants(),
                new ReflectionClass(Resource::class)->getConstant('WELL_KNOWN'),
                new ReflectionClass(Link::class)->getConstants(),
            ],
        );
    }

    public function testTheRulesHoldWhatTheyAreGivenAndTheirOwnOtherwise(): void
    {
        $ids = new Ids();
        self::assertSame([false, false], [$ids->http, $ids->ports]);
        self::assertSame(
            [true, false, true],
            [$ids->withHttp()->http, $ids->withHttp()->ports, $ids->withPorts()->ports],
        );
        self::assertSame(
            ['https://a.example', null, true, false],
            [
                $ids->origin('https://a.example/users/ana#key'),
                $ids->origin('http://a.example/users/ana'),
                $ids->sameOrigin('https://a.example/1', 'https://a.example/2'),
                $ids->sameOrigin('https://a.example/1', 'https://b.example/1'),
            ],
        );
        $limits = new Limits();
        $set = $limits->bytes(10)->depth(2);
        self::assertSame(
            [Limits::MOST_BYTES, Limits::MOST_DEPTH, 10, 2],
            [$limits->mostBytes(), $limits->mostDepth(), $set->mostBytes(), $set->mostDepth()],
        );
        $own = new Rules();
        self::assertSame(
            [false, Limits::MOST_BYTES, Context::Required, MediaReading::Strict],
            [$own->ids->http, $own->limits->mostBytes(), $own->context, $own->media],
        );
        $given = new Rules($ids->withHttp(), $set, Context::Assumed, MediaReading::Lenient);
        self::assertSame(
            [true, 10, Context::Assumed, MediaReading::Lenient],
            [$given->ids->http, $given->limits->mostBytes(), $given->context, $given->media],
        );
        self::assertSame(
            [true, false, false, true],
            [
                Media::isActivityJson('Application/Activity+JSON'),
                Media::isActivityJson(),
                Media::isActivityJson(self::UNQUOTED),
                Media::isActivityJson(self::UNQUOTED, MediaReading::Lenient),
            ],
        );
    }

    public function testADocumentIsFetchedAndItsAnswerRead(): void
    {
        $request = Document::fetch(Federated::KEY_ID, new Rules(), 'app/1.0');
        self::assertSame(
            [Method::Get, Federated::ACTOR, Limits::MOST_BYTES, 'app/1.0', true],
            [
                $request->method,
                $request->url()->expose(),
                $request->most,
                $request->headers()->get('User-Agent')?->expose(),
                str_contains((string) $request->headers()->get('Accept')?->expose(), Media::ACTIVITY_JSON),
            ],
        );
        self::assertSame(Federated::ACTOR, Document::of(Federated::KEY_ID));
        $answer = new Response(200, Headers::received([['Content-Type', Media::ACTIVITY_JSON]]), '{"id":"a"}');
        self::assertSame(
            ['{"id":"a"}', '{"id":"a"}'],
            [Document::answered($answer), Document::answered($answer, new Rules())],
        );
        $unquoted = new Response(200, Headers::received([['Content-Type', self::UNQUOTED]]), '{"id":"b"}');
        $lenient = new Rules(null, null, Context::Required, MediaReading::Lenient);
        self::assertSame('{"id":"b"}', Document::answered($unquoted, $lenient));
        $strict = Printing::thrown(static fn(): mixed => Document::answered($unquoted));
        self::assertInstanceOf(ActivityPubError::class, $strict);
        self::assertSame(Reason::NotActivityJson, $strict->reason);
    }

    public function testAnActorIsReadWithEachKeyItLists(): void
    {
        $actor = Actor::read(Federated::actor(), Federated::ACTOR);
        self::assertSame(
            [
                Federated::ACTOR, 'Person', 'ana', 'Ana', Federated::ACTOR . '/inbox', 'https://social.example/inbox',
                Federated::ACTOR . '/outbox', Federated::ACTOR . '/followers', Federated::ACTOR . '/following',
                'https://social.example/inbox',
            ],
            [
                $actor->id, $actor->kind, $actor->preferredUsername, $actor->name, $actor->inbox, $actor->sharedInbox,
                $actor->outbox, $actor->followers, $actor->following, $actor->delivered(),
            ],
        );
        self::assertCount(1, $actor->keys);
        $key = $actor->keys[0];
        self::assertSame(
            [Federated::KEY_ID, Federated::ACTOR, Federated::PEM, KeyKind::Ed25519],
            [$key->id, $key->owner, $key->pem, $key->publicKey()->kind()],
        );
    }

    public function testAKeyIsHeldByTheActorWhoseDocumentListsIt(): void
    {
        $held = Key::read(Federated::actor(), Federated::KEY_ID, new Rules());
        self::assertInstanceOf(Owned::class, $held);
        self::assertSame(
            [Federated::KEY_ID, Federated::ACTOR, KeyKind::Ed25519, false],
            [$held->keyId, $held->actor, $held->key->kind(), $held->isKept()],
        );
        $kept = Owned::kept(Federated::KEY_ID, Federated::ACTOR, PublicKey::fromPem(Federated::PEM));
        self::assertSame([Federated::KEY_ID, Federated::ACTOR, true], [$kept->keyId, $kept->actor, $kept->isKept()]);
        $claimed = self::claimed();
        self::assertSame(
            ['https://social.example/keys/1', Federated::ACTOR, Federated::ACTOR],
            [$claimed->keyId, $claimed->owner, $claimed->fetch(new Rules(), 'app/1.0')->url()->expose()],
        );
        $confirmed = $claimed->confirm(self::LISTING);
        self::assertSame(
            ['https://social.example/keys/1', Federated::ACTOR, false],
            [$confirmed->keyId, $confirmed->actor, $confirmed->isKept()],
        );
    }

    public function testADeliverySignedByRfc9421IsReadByItAndVerifiedAsItsSenders(): void
    {
        $request = Outbox::delivery(Federated::INBOX, Federated::FOLLOW, new Ids(), 'app/1.0');
        $request = Outbox::signMessage($request, Federated::KEY_ID, Federated::key());
        $headers = Federated::received($request);
        $signed = (new Inbox('inbox.example'))->check('POST', '/inbox', $headers, $request->payload()->expose());
        $owner = Key::read(Federated::actor(), $signed->keyId);
        self::assertInstanceOf(Owned::class, $owner);
        self::assertSame(Federated::ACTOR, $signed->verify($owner)->actor);
        $names = array_map(static fn(array $pair): string => strtolower($pair[0]), $request->headers()->pairs());
        self::assertContains('signature-input', $names);
        self::assertNotContains('date', $names);
    }

    public function testADeliverySignedByItsSenderIsVerifiedAsItsAndNamedTheSameEachTime(): void
    {
        $request = Outbox::delivery(Federated::INBOX, Federated::FOLLOW, new Ids(), 'app/1.0');
        $request = Outbox::sign($request, Federated::KEY_ID, Federated::key());
        $headers = Federated::received($request);
        $signed = (new Inbox('inbox.example'))->check('POST', '/inbox', $headers, $request->payload()->expose());
        $owner = Key::read(Federated::actor(), $signed->keyId);
        self::assertInstanceOf(Owned::class, $owner);
        $verified = $signed->verify($owner);
        self::assertSame([Federated::ACTOR, 'Follow'], [$verified->actor, $verified->activity->kind]);

        self::assertSame(
            [Method::Post, Federated::INBOX, Outbox::MOST_ANSWER_BYTES, Federated::FOLLOW],
            [$request->method, $request->url()->expose(), $request->most, $request->payload()->expose()],
        );
        self::assertSame(
            [Federated::KEY_ID, Federated::ACTOR],
            [$signed->keyId, $signed->fetch(new Rules(), 'app/1.0')->url()->expose()],
        );
        $again = Federated::signed()->verify($owner, new Rules());
        $activity = $verified->activity;
        self::assertSame(
            ['https://social.example/users/ana#follows/1', Federated::ACTOR],
            [$activity->id, $activity->actor],
        );
        self::assertSame(
            ['https://inbox.example/users/bo', null, null, null],
            [$activity->object?->id, $activity->object?->kind, $activity->object?->actor, $activity->object?->object],
        );
        self::assertMatchesRegularExpression('/\A[0-9a-f]{64}\z/', $verified->name);
        self::assertSame($verified->name, $again->name);
    }

    public function testAnInboxHoldsItsHostAndWhatItDemands(): void
    {
        $inbox = new Inbox(Federated::HOST);
        $demanding = $inbox->covering(['(request-target)', 'host', 'date', 'user-agent']);
        self::assertSame([Federated::HOST, Federated::HOST], [$inbox->host, $demanding->host]);
        $request = Federated::delivered();
        [$headers, $body] = [Federated::received($request), $request->payload()->expose()];
        $covering = $inbox->covering(['(request-target)', 'host', 'date']);
        self::assertSame(Federated::KEY_ID, $covering->check('POST', '/inbox', $headers, $body)->keyId);
        // The signature covers no `User-Agent`, which the inbox demands.
        $uncovered = Printing::thrown(static fn(): mixed => $demanding->check('POST', '/inbox', $headers, $body));
        self::assertInstanceOf(ActivityPubError::class, $uncovered);
        self::assertSame([Reason::Signature, 'uncovered'], [$uncovered->reason, $uncovered->kind()]);
        // Signed now and checked long after, the delivery is past the minute either way the inbox takes.
        $clock = new StoppedClock(new DateTimeImmutable('2100-01-01T00:00:00Z'));
        $within = $inbox->within(60_000);
        $late = Printing::thrown(static fn(): mixed => $within->check('POST', '/inbox', $headers, $body, $clock));
        self::assertInstanceOf(ActivityPubError::class, $late);
        self::assertSame([Reason::Signature, 'stale'], [$late->reason, $late->kind()]);
    }

    public function testAnActivityIsReadWithWhatItCarries(): void
    {
        $activity = Activity::read(
            '{"@context":"https://www.w3.org/ns/activitystreams","type":"Undo","actor":"https://a.example/u",'
            . '"object":{"id":"https://a.example/f/1","type":"Follow","actor":"https://a.example/u",'
            . '"object":"https://b.example/v"}}',
            new Rules(),
        );
        $object = $activity->object;
        self::assertSame(
            [
                'Undo', null, 'https://a.example/u', 'https://a.example/f/1', 'Follow', 'https://a.example/u',
                'https://b.example/v',
            ],
            [
                $activity->kind, $activity->id, $activity->actor, $object?->id, $object?->kind, $object?->actor,
                $object?->object,
            ],
        );
    }

    public function testWebFingerAsksReadsAndWritesAnAccount(): void
    {
        $account = Account::parse('@Ana@Social.Example');
        self::assertSame(
            ['Ana', 'social.example', 'acct:Ana@social.example'],
            [$account->user, $account->host, $account->uri()],
        );
        $resource = Resource::ofAccount(Account::parse('ana@social.example'));
        $url = Resource::parse(Federated::ACTOR);
        self::assertSame(
            ['social.example', 'ana', 'acct:ana@social.example', 'social.example', null, Federated::ACTOR],
            [$resource->host, $resource->account?->user, $resource->uri(), $url->host, $url->account, $url->uri()],
        );
        $request = $resource->request(['self'], 'app/1.0', (new Limits())->bytes(1000));
        self::assertSame(
            ['https://social.example/.well-known/webfinger?resource=acct%3Aana%40social.example&rel=self', 1000],
            [$request->url()->expose(), $request->most],
        );
        self::assertSame(Limits::MOST_BYTES, $resource->request([], 'app/1.0')->most);
        $asked = Asked::of('resource=acct%3Aana%40social.example&rel=self');
        self::assertSame(['acct:ana@social.example', ['self']], [$asked->resource->uri(), $asked->rels]);

        $self = (new Link(Link::SELF_REL))->typed(Media::ACTIVITY_JSON)->to(Federated::ACTOR);
        $follow = 'https://social.example/follow?uri={uri}';
        $subscribe = (new Link('http://ostatus.org/schema/1.0/subscribe'))->templated($follow);
        self::assertSame(
            ['self', Media::ACTIVITY_JSON, Federated::ACTOR, null, null, null, $follow],
            [
                $self->rel, $self->kind, $self->href, $self->template, $subscribe->kind, $subscribe->href,
                $subscribe->template,
            ],
        );
        $jrd = (new Jrd('acct:ana@social.example'))->alias('https://social.example/@ana')
            ->link($subscribe)
            ->link($self);
        self::assertSame(
            ['acct:ana@social.example', ['https://social.example/@ana'], 2, Federated::ACTOR, Federated::ACTOR, true],
            [
                $jrd->subject, $jrd->aliases, \count($jrd->links), $jrd->actor(), $jrd->actor(MediaReading::Lenient),
                $jrd->names($resource),
            ],
        );
        $written = $jrd->toJson();
        self::assertSame($written, Jrd::read($written)->toJson());
        self::assertSame($written, Jrd::read($written, new Limits())->toJson());
        $typed = (new Link('self'))->typed(self::UNQUOTED)->to(Federated::ACTOR);
        $unquoted = (new Jrd('acct:ana@social.example'))->link($typed);
        self::assertSame(Federated::ACTOR, $unquoted->actor(MediaReading::Lenient));
        $strict = Printing::thrown(static fn(): mixed => $unquoted->actor());
        self::assertInstanceOf(ActivityPubError::class, $strict);
        self::assertSame(Reason::NoActor, $strict->reason);
        $ofActor = Jrd::ofActor(Account::parse('ana@social.example'), Federated::ACTOR);
        self::assertSame(
            ['acct:ana@social.example', [Federated::ACTOR], Federated::ACTOR],
            [$ofActor->subject, $ofActor->aliases, $ofActor->actor()],
        );
    }

    public function testNodeInfoIsLocatedReadAndWritten(): void
    {
        $discover = Located::discover('social.example', 'app/1.0', (new Limits())->bytes(500));
        self::assertSame(
            ['https://social.example/.well-known/nodeinfo', 500, Limits::MOST_BYTES],
            [$discover->url()->expose(), $discover->most, Located::discover('social.example', 'app/1.0')->most],
        );
        $located = Located::read(Located::links('https://social.example/nodeinfo/2.1'), new Limits());
        $fetch = $located->fetch('app/1.0', (new Limits())->bytes(700));
        self::assertSame(
            ['2.1', 'https://social.example/nodeinfo/2.1', 'https://social.example/nodeinfo/2.1', 700],
            [$located->version, $located->href, $fetch->url()->expose(), $fetch->most],
        );
        self::assertSame(Limits::MOST_BYTES, $located->fetch('app/1.0')->most);

        $software = new Software('lunarlight', '0.1.0', 'https://git.example/lunarlight');
        $usage = new Usage(10, 5, 2, Usage::MOST_COUNT);
        $info = new NodeInfo('2.1', $software, ['activitypub'], true, $usage, 'Relay');
        self::assertSame(
            ['lunarlight', '0.1.0', 'https://git.example/lunarlight', null, 10, 5, 2, Usage::MOST_COUNT],
            [
                $software->name, $software->version, $software->repository, $software->homepage, $usage->users,
                $usage->activeHalfYear, $usage->activeMonth, $usage->localPosts,
            ],
        );
        $read = NodeInfo::read($info->toJson(), new Limits());
        self::assertSame(
            ['2.1', 'lunarlight', ['activitypub'], true, 10, Usage::MOST_COUNT, 'Relay'],
            [
                $read->version, $read->software->name, $read->protocols, $read->openRegistrations, $read->usage->users,
                $read->usage->localPosts, $read->nodeName,
            ],
        );
        $bare = new NodeInfo('2.0', new Software('relay'), ['activitypub']);
        self::assertSame(
            [null, null, null, null, null, null],
            [
                $bare->openRegistrations, $bare->nodeName, $bare->usage->users, $bare->usage->activeHalfYear,
                $bare->usage->activeMonth, $bare->usage->localPosts,
            ],
        );
        self::assertSame(
            [null, null, null],
            [$bare->software->version, $bare->software->repository, $bare->software->homepage],
        );
        $limits = [['limits', '{"posts":5,"bytes":1.50}']];
        self::assertStringContainsString(
            '"metadata":{"nodeName":"Relay","limits":{"posts":5,"bytes":1.50}}',
            $info->toJson($limits),
        );
        self::assertStringStartsWith(
            '{"metadata":{"limits":{"bytes":1.5,"posts":5},"nodeName":"Relay"}',
            $info->toJsonSorted($limits),
        );
        self::assertSame($info->toJson([]), $info->toJson());
        self::assertSame($info->toJsonSorted([]), $info->toJsonSorted());
    }

    /** @return array<string, array{Closure(): mixed, Reason, string, ?int, ?int}> */
    public static function refused(): array
    {
        $typed = Headers::received([['Content-Type', Media::ACTIVITY_JSON]]);
        $key = static fn(): PublicKey => PublicKey::fromPem(Federated::PEM);

        return [
            'an id over plain HTTP' => [
                static fn(): mixed => Document::fetch('http://a.example/u', new Rules(), 'app/1.0'),
                Reason::BadId, 'bad_id', null, null,
            ],
            'an answer that is no success' => [
                static fn(): mixed => Document::answered(new Response(404, $typed)),
                Reason::Status, 'status', 404, null,
            ],
            'an answer longer than was read' => [
                static fn(): mixed => Document::answered(new Response(200, $typed, null, 16)),
                Reason::TooLarge, 'too_large', null, 16,
            ],
            'an answer of another media type' => [
                static fn(): mixed => Document::answered(
                    new Response(200, Headers::received([['Content-Type', 'text/html']]), '{}'),
                ),
                Reason::NotActivityJson, 'not_activity_json', null, null,
            ],
            'an activity that is no object' => [
                static fn(): mixed => Activity::read('[]'), Reason::NotObject, 'not_object', null, null,
            ],
            'an actor of another id' => [
                static fn(): mixed => Actor::read(Federated::actor(), 'https://social.example/users/bo'),
                Reason::Misnamed, 'misnamed', null, null,
            ],
            'a key kept for an actor of another origin' => [
                static fn(): mixed => Owned::kept(Federated::KEY_ID, 'https://other.example/ana', $key()),
                Reason::Misnamed, 'misnamed', null, null,
            ],
            'a key the owner does not list' => [
                static fn(): mixed => self::claimed()->confirm(Federated::actor()),
                Reason::Unconfirmed, 'unconfirmed', null, null,
            ],
            'a delivery with no signature' => [
                static fn(): mixed => (new Inbox(Federated::HOST))->check('POST', '/inbox', Headers::received([]), ''),
                Reason::Signature, 'unsigned', null, null,
            ],
            'a delivery verified with another key' => [
                static fn(): mixed => Federated::signed()->verify(
                    Owned::kept(Federated::ACTOR . '#other', Federated::ACTOR, $key()),
                ),
                Reason::Misnamed, 'misnamed', null, null,
            ],
            'a delivery to an inbox over plain HTTP' => [
                static fn(): mixed => Outbox::delivery('http://inbox.example/inbox', '{}', new Ids(), 'app/1.0'),
                Reason::BadId, 'bad_id', null, null,
            ],
            'an account with no host' => [
                static fn(): mixed => Account::parse('nobody'), Reason::BadResource, 'bad_resource', null, null,
            ],
            'a query that asks of nothing' => [
                static fn(): mixed => Asked::of('rel=self'), Reason::Missing, 'missing', null, null,
            ],
            'a JRD that names no actor' => [
                static fn(): mixed => (new Jrd('acct:ana@social.example'))->actor(),
                Reason::NoActor, 'no_actor', null, null,
            ],
            'a discovery document that lists no schema' => [
                static fn(): mixed => Located::read('{"links":[]}'), Reason::NoSchema, 'no_schema', null, null,
            ],
            'metadata with a key twice, sorted' => [
                static fn(): mixed => new NodeInfo('2.1', new Software('relay'), [])
                    ->toJsonSorted([['a', '{"b":1,"b":2}']]),
                Reason::Repeated, 'repeated', null, null,
            ],
        ];
    }

    #[DataProvider('refused')]
    public function testWhatIsRefusedSaysWhy(
        Closure $call,
        Reason $reason,
        string $kind,
        ?int $status,
        ?int $most,
    ): void {
        $refused = Printing::thrown($call);
        self::assertInstanceOf(ActivityPubError::class, $refused);
        self::assertSame(InvalidArgumentException::class, get_parent_class($refused));
        self::assertSame(
            [$reason, $reason, $kind, $status, $most],
            [$refused->reason, $refused->reason(), $refused->kind(), $refused->status, $refused->most],
        );
        self::assertContains('activitypub.kind.' . $reason->value, Said::ids($refused->said()));
        $code = Code::declare('ACME-1', 422, 'Not federated', 'Send it again.', 'https://acme.example/errors');
        self::assertSame($refused->getMessage(), $refused->explain($code)->detail());
    }

    /** @return array<string, array{Closure(): mixed, class-string, string}> */
    public static function wrong(): array
    {
        $info = static fn(): NodeInfo => new NodeInfo('2.1', new Software('relay'), []);
        $clock = 'a Lunarlight\Clock\Clock or a Psr\Clock\ClockInterface was expected';

        return [
            'a relation that is no text' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => Resource::parse('ana@social.example')->request([1], 'app/1.0'),
                TypeError::class,
                'a text of UTF-8 was expected',
            ],
            'metadata that is no pair' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => $info()->toJson(['limits']),
                TypeError::class,
                'each is a pair of a name and a value',
            ],
            'metadata whose name is no text' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => $info()->toJsonSorted([[1, '{}']]),
                TypeError::class,
                'a text of UTF-8 was expected',
            ],
            'a clock that is none, checking' => [
                static fn(): mixed => (new Inbox(Federated::HOST))
                    // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                    ->check('POST', '/inbox', Headers::received([]), '', 'now'),
                TypeError::class,
                $clock,
            ],
            'a clock that is none, signing' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => Outbox::sign(Federated::delivered(), Federated::KEY_ID, Federated::key(), 'now'),
                TypeError::class,
                $clock,
            ],
            'a clock that is none, signing a message' => [
                static fn(): mixed => Outbox::signMessage(
                    Federated::delivered(),
                    Federated::KEY_ID,
                    Federated::key(),
                    // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                    'now',
                ),
                TypeError::class,
                $clock,
            ],
            'a limit below zero' => [
                static fn(): mixed => (new Limits())->depth(-1),
                ValueError::class,
                'a limit is a count from 0, not -1',
            ],
            'a usage below zero' => [
                static fn(): mixed => new Usage(null, null, null, -1),
                ValueError::class,
                'a usage is a count from 0, not -1',
            ],
        ];
    }

    #[DataProvider('wrong')]
    public function testWhatIsNoArgumentIsRefused(Closure $call, string $class, string $said): void
    {
        $refused = Printing::thrown($call);
        self::assertSame([$class, $said], [$refused::class, $refused->getMessage()]);
    }

    /** The key whose own document names Ana as its owner. */
    private static function claimed(): Claimed
    {
        $claimed = Key::read(self::KEY_DOCUMENT, 'https://social.example/keys/1');
        self::assertInstanceOf(Claimed::class, $claimed);

        return $claimed;
    }
}
