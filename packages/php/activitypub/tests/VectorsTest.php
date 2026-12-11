<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\Tests;

use DateTimeImmutable;
use Lunarlight\ActivityPub\Activity;
use Lunarlight\ActivityPub\ActivityPubError;
use Lunarlight\ActivityPub\Actor;
use Lunarlight\ActivityPub\Claimed;
use Lunarlight\ActivityPub\Context;
use Lunarlight\ActivityPub\Delivery;
use Lunarlight\ActivityPub\Fetch;
use Lunarlight\ActivityPub\Ids;
use Lunarlight\ActivityPub\Inbox;
use Lunarlight\ActivityPub\Limits;
use Lunarlight\ActivityPub\Media;
use Lunarlight\ActivityPub\NodeInfo\Located;
use Lunarlight\ActivityPub\NodeInfo\NodeInfo;
use Lunarlight\ActivityPub\Outbox;
use Lunarlight\ActivityPub\PublicKey;
use Lunarlight\ActivityPub\Rules;
use Lunarlight\ActivityPub\SigningKey;
use Lunarlight\ActivityPub\WebFinger\Jrd;
use Lunarlight\ActivityPub\WebFinger\Link;
use Lunarlight\ActivityPub\WebFinger\Resource;
use Lunarlight\ActivityPub\WebFinger\WebFinger;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Http\HeaderError;
use Lunarlight\Http\MediaReading;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Secret\Secret;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;
use RuntimeException;

/**
 * Each vector of `vectors/activitypub/`, answered as the Rust crate's `tests/vectors.rs`
 * describes them: the first directory of a case, and for WebFinger, NodeInfo and the outbox its
 * second, says what it does. What is not given is `null`.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'activitypub';

    /** @var list<string> the directories of the case, below `vectors/activitypub/` */
    private array $case = [];

    #[Override]
    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(string $path): void
    {
        $at = strpos($path, '/vectors/activitypub/');
        self::assertNotFalse($at);
        $this->case = explode('/', substr($path, $at + \strlen('/vectors/activitypub/')));
        parent::testTheVectorIsAnswered($path);
    }

    #[Override]
    protected function answer(Input $input): array
    {
        try {
            return ['ok' => $this->answered($this->case[0], $this->case[1] ?? '', $input)];
        } catch (ActivityPubError $refused) {
            return ['error' => $refused->kind];
        } catch (HeaderError $refused) {
            // A request whose agent cannot be written as one header, as http's vectors write one.
            return ['error' => $refused->kind, 'at' => $refused->at];
        }
    }

    private function answered(string $kind, string $sort, Input $input): mixed
    {
        return match ($kind) {
            'id' => self::id($input),
            'media' => Media::isActivityJson(
                $input->maybe('content_type'),
                MediaReading::from($input->maybe('reading') ?? 'strict'),
            ),
            'actor' => self::actor($input),
            'key' => self::keyed($input),
            'activity' => self::activity($input),
            'inbox' => self::inbox($input),
            'webfinger' => self::finger($sort, $input),
            'nodeinfo' => self::node($sort, $input),
            'outbox' => self::delivered($sort, $input),
            default => throw new RuntimeException("no such kind of case: {$kind}"),
        };
    }

    /** The rules an input states, each `false` where it is left out. */
    private static function rules(Input $input): Rules
    {
        $given = $input->object('rules');
        $ids = new Ids($given->any('http') === true, $given->any('ports') === true);

        return new Rules(ids: $ids, context: $given->any('assumed') === true ? Context::Assumed : Context::Required);
    }

    /** @return array<string, string> */
    private static function id(Input $input): array
    {
        $id = $input->text('id');
        $rules = self::rules($input);
        $origin = $rules->ids->origin($id) ?? throw new ActivityPubError('bad_id');

        return ['origin' => $origin, 'document' => Ids::documentOf($id)];
    }

    /** @return array<string, mixed> */
    private static function actor(Input $input): array
    {
        $body = $input->text('body');
        $id = $input->text('id');
        $actor = Actor::read($body, $id, self::rules($input));

        return [
            'id' => $actor->id,
            'type' => $actor->kind,
            'preferred_username' => $actor->preferredUsername,
            'name' => $actor->name,
            'inbox' => $actor->inbox,
            'shared_inbox' => $actor->sharedInbox,
            'delivered' => $actor->delivered(),
            'outbox' => $actor->outbox,
            'followers' => $actor->followers,
            'following' => $actor->following,
            'keys' => array_map(static fn($key): array => ['id' => $key->id, 'owner' => $key->owner], $actor->keys),
        ];
    }

    /** @return array<string, mixed> */
    private static function held(string $actor, bool $claimed, PublicKey $key): array
    {
        return ['actor' => $actor, 'claimed' => $claimed, 'key' => ['type' => $key->kind(), 'bits' => $key->bits()]];
    }

    /** @return array<string, mixed> */
    private static function keyed(Input $input): array
    {
        $rules = self::rules($input);
        $body = $input->text('body');
        $keyId = $input->text('key_id');
        $owner = $input->maybe('owner');
        $found = Actor::key($body, $keyId, $rules);
        if (!$found instanceof Claimed) {
            return self::held($found->actor, false, $found->key);
        }
        if ($owner === null) {
            return ['actor' => $found->owner, 'claimed' => true, 'key' => null];
        }
        $owned = $found->confirm($owner, $rules);

        return self::held($owned->actor, true, $owned->key);
    }

    /** @return array<string, mixed> */
    private static function activity(Input $input): array
    {
        $body = $input->text('body');
        $activity = Activity::read($body, self::rules($input));
        $object = $activity->object;

        return [
            'type' => $activity->kind,
            'id' => $activity->id,
            'actor' => $activity->actor,
            'object' => $object === null ? null : [
                'id' => $object->id,
                'type' => $object->kind,
                'actor' => $object->actor,
                'object' => $object->object,
            ],
        ];
    }

    /**
     * The headers an input lists, each a name and a value.
     *
     * @return list<array{string, string}>
     */
    private static function headers(Input $input): array
    {
        return array_map(static function (mixed $pair): array {
            self::assertIsArray($pair);
            [$name, $value] = $pair;
            self::assertIsString($name);
            self::assertIsString($value);

            return [$name, $value];
        }, $input->list('headers'));
    }

    /** @return array<string, string> */
    private static function inbox(Input $input): array
    {
        $rules = self::rules($input);
        $window = $input->any('window') ?? 300;
        self::assertIsInt($window);
        $delivery = new Delivery(
            $input->text('method'),
            $input->text('path'),
            self::headers($input),
            $input->text('body'),
        );
        $host = $input->text('host');
        $now = new StoppedClock(new DateTimeImmutable($input->text('now')));
        $document = $input->text('key_document');
        $owner = $input->maybe('owner_document');
        $signed = new Inbox($host)->within($window * 1000)->check($delivery, $now);
        self::assertSame(Ids::documentOf($signed->keyId()), $signed->fetch($rules, 'vectors')->url->expose());
        $found = Actor::key($document, $signed->keyId(), $rules);
        $owned = $found instanceof Claimed ? $found->confirm($owner ?? '', $rules) : $found;
        $verified = $signed->verify($owned, $rules);

        return ['actor' => $verified->actor, 'key_id' => $signed->keyId(), 'type' => $verified->activity->kind];
    }

    private static function finger(string $sort, Input $input): mixed
    {
        if ($sort === 'request') {
            $resource = $input->text('resource');
            $rels = $input->texts('rels');
            $agent = $input->maybe('agent') ?? 'vectors';
            $request = WebFinger::request(Resource::parse($resource), $rels, $agent);

            return ['url' => $request->url->expose()];
        }
        if ($sort === 'asked') {
            [$resource, $rels] = WebFinger::asked($input->text('query'));

            return ['resource' => $resource->uri(), 'host' => $resource->host, 'rels' => $rels];
        }
        $body = $input->text('body');
        $named = $input->maybe('resource');
        $jrd = Jrd::read($body);
        if ($sort === 'written') {
            return $jrd->toJson();
        }
        try {
            $actor = $jrd->actor();
        } catch (ActivityPubError) {
            $actor = null;
        }

        return [
            'subject' => $jrd->subject,
            'aliases' => $jrd->aliases,
            'links' => array_map(static fn(Link $link): array => [
                'rel' => $link->rel,
                'type' => $link->kind,
                'href' => $link->href,
                'template' => $link->template,
            ], $jrd->links),
            'actor' => $actor,
            'names' => $named === null ? null : $jrd->names(Resource::parse($named)),
        ];
    }

    private static function node(string $sort, Input $input): mixed
    {
        if ($sort === 'links') {
            return NodeInfo::links($input->text('href'));
        }
        if ($sort === 'written') {
            return NodeInfo::read($input->text('body'))->toJson();
        }
        if ($sort === 'located') {
            $located = Located::read($input->text('body'), new Limits());

            return ['version' => $located->version, 'href' => $located->href];
        }
        $info = NodeInfo::read($input->text('body'));

        return [
            'version' => $info->version,
            'software' => [
                'name' => $info->software->name,
                'version' => $info->software->version,
                'repository' => $info->software->repository,
                'homepage' => $info->software->homepage,
            ],
            'protocols' => $info->protocols,
            'open_registrations' => $info->openRegistrations,
            'usage' => [
                'users' => $info->usage->users,
                'active_half_year' => $info->usage->activeHalfYear,
                'active_month' => $info->usage->activeMonth,
                'local_posts' => $info->usage->localPosts,
            ],
            'node_name' => $info->nodeName,
        ];
    }

    /** @return array<string, mixed> */
    private static function delivered(string $sort, Input $input): array
    {
        if ($sort === 'outcome') {
            $response = new Response($input->number('status'), self::headers($input), '');
            $outcome = Outbox::outcome($response);

            return ['outcome' => $outcome->kind, 'after' => $outcome->after, 'status' => $outcome->status];
        }
        $jwk = Secret::of(json_encode($input->any('key'), JSON_THROW_ON_ERROR));
        $keyId = $input->text('key_id');
        $now = new StoppedClock(new DateTimeImmutable($input->text('now')));
        if ($sort === 'sign') {
            $request = new Request('POST', $input->text('url'), [], $input->text('body'), 1);
        } elseif ($sort === 'deliver') {
            $rules = self::rules($input);
            $inbox = $input->text('inbox');
            $request = Outbox::delivery($inbox, $input->text('body'), $rules->ids, $input->text('agent'));
        } else {
            $request = Fetch::request($input->text('id'), self::rules($input), $input->text('agent'));
        }
        $signed = Outbox::sign($request, $keyId, SigningKey::fromJwk($jwk), $now);

        return [
            'method' => $signed->method,
            'url' => $signed->url->expose(),
            'headers' => array_map(
                static fn(array $header): array => [$header[0], $header[1]->expose()],
                $signed->headers,
            ),
        ];
    }
}
