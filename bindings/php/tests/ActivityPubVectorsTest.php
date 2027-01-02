<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use DateTimeImmutable;
use Lunarlight\ActivityPub\Activity;
use Lunarlight\ActivityPub\ActivityPubError;
use Lunarlight\ActivityPub\Actor;
use Lunarlight\ActivityPub\ActorKey;
use Lunarlight\ActivityPub\Claimed;
use Lunarlight\ActivityPub\Context;
use Lunarlight\ActivityPub\Document;
use Lunarlight\ActivityPub\Ids;
use Lunarlight\ActivityPub\Inbox;
use Lunarlight\ActivityPub\Key;
use Lunarlight\ActivityPub\Media;
use Lunarlight\ActivityPub\NodeInfo\Located;
use Lunarlight\ActivityPub\NodeInfo\NodeInfo;
use Lunarlight\ActivityPub\Outbox;
use Lunarlight\ActivityPub\Owned;
use Lunarlight\ActivityPub\Rules;
use Lunarlight\ActivityPub\WebFinger\Asked;
use Lunarlight\ActivityPub\WebFinger\Jrd;
use Lunarlight\ActivityPub\WebFinger\Link;
use Lunarlight\ActivityPub\WebFinger\Resource;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Crypto\Jwk;
use Lunarlight\Crypto\PublicKey;
use Lunarlight\Http\Headers;
use Lunarlight\Http\MediaReading;
use Lunarlight\Http\Method;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Tests\Support\Files;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;
use RuntimeException;

/**
 * Every vector of `vectors/activitypub/`, answered by the extension's classes as the crate's own
 * runner answers it: which ids are taken, which media types are ActivityPub's, actors, keys and
 * activities read, a delivery checked and verified, WebFinger and NodeInfo asked, read and written,
 * and a delivery signed with the inbox's answer read. The shapes are written at the head of
 * `crates/lunarlight-activitypub/tests/vectors.rs`. Every field of a case is read before anything
 * is made of them, as a refusal ends the case.
 */
final class ActivityPubVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'activitypub';

    /** Who a request says sends it where a case does not say. */
    private const string AGENT = 'vectors';

    /** How a metadata value of a case is written as the JSON text it is, as the crate's runner writes it. */
    private const int WRITTEN = JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE
        | JSON_PRESERVE_ZERO_FRACTION;

    /** The kind of the vector being answered: the first directory of its case, and the second where it has one. */
    private string $kind = '';

    #[Override]
    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(string $path): void
    {
        $case = substr($path, \strlen(Files::repository('vectors/' . self::COMPONENT) . '/'));
        $this->kind = implode('/', \array_slice(explode('/', $case), 0, 2));
        parent::testTheVectorIsAnswered($path);
    }

    protected function answer(Input $input): array
    {
        [$kind, $part] = explode('/', $this->kind) + [1 => ''];
        try {
            return match ($kind) {
                'id' => self::id($input),
                'media' => ['ok' => self::media($input)],
                'actor' => ['ok' => self::actor($input)],
                'key' => ['ok' => self::keyed($input)],
                'activity' => ['ok' => self::activity($input)],
                'inbox' => ['ok' => self::inbox($input)],
                'webfinger' => self::webfinger($part, $input),
                'nodeinfo' => ['ok' => self::nodeinfo($part, $input)],
                'outbox' => self::outbox($part, $input),
                default => throw new RuntimeException("no kind of case {$this->kind}"),
            };
        } catch (ActivityPubError $refused) {
            return ['error' => $refused->kind()];
        }
    }

    /** The rules a case's `rules` describe: the crate's own where it has none. */
    private static function rules(Input $input): Rules
    {
        $ruled = $input->object('rules');
        [$http, $ports, $assumed] = [$ruled->any('http'), $ruled->any('ports'), $ruled->any('assumed')];
        $ids = new Ids();
        $ids = $http === true ? $ids->withHttp() : $ids;
        $ids = $ports === true ? $ids->withPorts() : $ids;

        return new Rules($ids, null, $assumed === true ? Context::Assumed : Context::Required);
    }

    /** @return array<string, mixed> */
    private static function id(Input $input): array
    {
        [$id, $rules] = [$input->text('id'), self::rules($input)];
        $origin = $rules->ids->origin($id);

        return $origin === null
            ? ['error' => 'bad_id']
            : ['ok' => ['origin' => $origin, 'document' => Document::of($id)]];
    }

    private static function media(Input $input): bool
    {
        [$type, $reading] = [$input->maybe('content_type'), $input->maybe('reading')];

        return Media::isActivityJson($type, MediaReading::from($reading ?? 'strict'));
    }

    /** @return array<string, mixed> */
    private static function actor(Input $input): array
    {
        [$id, $body, $rules] = [$input->text('id'), $input->text('body'), self::rules($input)];
        $actor = Actor::read($body, $id, $rules);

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
            'keys' => array_map(
                static fn(ActorKey $key): array => ['id' => $key->id, 'owner' => $key->owner],
                $actor->keys,
            ),
        ];
    }

    /** @return array{actor: string, claimed: bool, key: ?array{type: string, bits: int}} */
    private static function held(Owned $owned, bool $claimed): array
    {
        return [
            'actor' => $owned->actor,
            'claimed' => $claimed,
            'key' => ['type' => $owned->key->kind()->value, 'bits' => $owned->key->bits()],
        ];
    }

    /** @return array{actor: string, claimed: bool, key: ?array{type: string, bits: int}} */
    private static function keyed(Input $input): array
    {
        [$keyId, $body, $owner] = [$input->text('key_id'), $input->text('body'), $input->maybe('owner')];
        $rules = self::rules($input);
        $found = Key::read($body, $keyId, $rules);
        if ($found instanceof Owned) {
            return self::held($found, false);
        }
        if ($owner === null) {
            return ['actor' => $found->owner, 'claimed' => true, 'key' => null];
        }

        return self::held($found->confirm($owner, $rules), true);
    }

    /** @return array<string, mixed> */
    private static function activity(Input $input): array
    {
        [$body, $rules] = [$input->text('body'), self::rules($input)];
        $activity = Activity::read($body, $rules);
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

    /** @return array{actor: string, key_id: string, type: string, name: string} */
    private static function inbox(Input $input): array
    {
        [$host, $method, $path, $body] = [
            $input->text('host'), $input->text('method'), $input->text('path'), $input->text('body'),
        ];
        /** @var list<array{string, string}> $pairs the pairs a vector writes */
        $pairs = $input->list('headers');
        [$now, $document, $listing] = [
            $input->text('now'), $input->maybe('key_document'), $input->maybe('owner_document'),
        ];
        $kept = $input->has('kept') ? $input->object('kept') : null;
        [$keptId, $keptActor, $keptPem] = $kept === null
            ? [null, null, null]
            : [$kept->text('key_id'), $kept->text('actor'), $kept->text('pem')];
        $window = $input->has('window') ? $input->number('window') : 300;
        $rules = self::rules($input);

        $inbox = (new Inbox($host))->within($window * 1000);
        $clock = new StoppedClock(new DateTimeImmutable($now));
        $signed = $inbox->check($method, $path, Headers::received($pairs), $body, $clock);
        $asked = $signed->fetch($rules, self::AGENT)->url()->expose();
        if ($asked !== Document::of($signed->keyId)) {
            throw new RuntimeException("the key's document is asked at {$asked}");
        }
        $owned = match (true) {
            $keptId !== null && $document === null => Owned::kept(
                $keptId,
                (string) $keptActor,
                PublicKey::fromPem((string) $keptPem),
                $rules,
            ),
            $keptId === null && $document !== null => self::fetched($document, $listing, $signed->keyId, $rules),
            default => throw new RuntimeException('a case gives the key\'s document or a kept key'),
        };
        $verified = $signed->verify($owned, $rules);

        return [
            'actor' => $verified->actor,
            'key_id' => $signed->keyId,
            'type' => $verified->activity->kind,
            'name' => $verified->name,
        ];
    }

    /** The key `document` holds for `keyId`, confirmed by `listing`, its owner's document, where it names one. */
    private static function fetched(string $document, ?string $listing, string $keyId, Rules $rules): Owned
    {
        $found = Key::read($document, $keyId, $rules);
        if ($found instanceof Claimed) {
            $listing ??= throw new RuntimeException("the key's document names its owner, and the case gives none");

            return $found->confirm($listing, $rules);
        }

        return $found;
    }

    /** @return array<string, mixed> */
    private static function webfinger(string $part, Input $input): array
    {
        return match ($part) {
            'request' => self::asking($input),
            'asked' => ['ok' => self::asked($input)],
            'written' => ['ok' => Jrd::read($input->text('body'))->toJson()],
            'read' => ['ok' => self::jrd($input)],
            default => throw new RuntimeException("no kind of case webfinger/{$part}"),
        };
    }

    /** @return array<string, mixed> the URL asked, or the header fault of the agent */
    private static function asking(Input $input): array
    {
        [$resource, $rels, $agent] = [$input->text('resource'), $input->texts('rels'), $input->maybe('agent')];
        $request = Resource::parse($resource)->request($rels, $agent ?? self::AGENT);

        return self::unsendable($request) ?? ['ok' => ['url' => $request->url()->expose()]];
    }

    /** @return array{resource: string, host: string, rels: list<string>} */
    private static function asked(Input $input): array
    {
        $asked = Asked::of($input->text('query'));

        return ['resource' => $asked->resource->uri(), 'host' => $asked->resource->host, 'rels' => $asked->rels];
    }

    /** @return array<string, mixed> */
    private static function jrd(Input $input): array
    {
        [$body, $resource] = [$input->text('body'), $input->maybe('resource')];
        $jrd = Jrd::read($body);
        $names = $resource === null ? null : $jrd->names(Resource::parse($resource));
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
            'names' => $names,
        ];
    }

    private static function nodeinfo(string $part, Input $input): mixed
    {
        if ($part === 'links') {
            return Located::links($input->text('href'));
        }
        if ($part === 'ordered') {
            [$body, $order] = [$input->text('body'), $input->text('order')];
            /** @var list<array{string, string}> $metadata the pairs of a name and a text a vector writes */
            $metadata = $input->list('metadata');
            $info = NodeInfo::read($body);

            return match ($order) {
                'schema' => $info->toJson($metadata),
                'sorted' => $info->toJsonSorted($metadata),
                default => throw new RuntimeException("no such order as {$order}"),
            };
        }
        if ($part === 'written') {
            $body = $input->text('body');
            $metadata = array_map(
                static fn(mixed $pair): array => \is_array($pair) && \count($pair) === 2 && \is_string($pair[0])
                    ? [$pair[0], json_encode($pair[1], self::WRITTEN)]
                    : throw new RuntimeException('metadata is a list of pairs of a name and a value'),
                $input->list('metadata'),
            );

            return NodeInfo::read($body)->toJson($metadata);
        }

        return match ($part) {
            'located' => self::located($input->text('body')),
            'read' => self::read($input->text('body')),
            default => throw new RuntimeException("no kind of case nodeinfo/{$part}"),
        };
    }

    /** @return array{version: string, href: string} */
    private static function located(string $body): array
    {
        $located = Located::read($body);

        return ['version' => $located->version, 'href' => $located->href];
    }

    /** @return array<string, mixed> */
    private static function read(string $body): array
    {
        $info = NodeInfo::read($body);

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
    private static function outbox(string $part, Input $input): array
    {
        if ($part === 'outcome') {
            [$status, $pairs] = [$input->number('status'), $input->list('headers')];
            /** @var list<array{string, string}> $pairs the pairs a vector writes */
            $outcome = Outbox::outcome(new Response($status, Headers::received($pairs)));
            $wait = $outcome->retryAfter;

            return ['ok' => [
                'outcome' => $outcome->kind->value,
                'retry_after' => $wait === null ? null : $wait / 1000.0,
                'status' => $outcome->status,
            ]];
        }
        [$keyId, $key, $now] = [$input->text('key_id'), $input->any('key'), $input->text('now')];
        $message = $input->has('message') && $input->any('message') === true;
        if ($part === 'sign') {
            [$url, $body] = [$input->text('url'), $input->text('body')];

            return self::signed((new Request(Method::Post, $url))->body($body), $keyId, $key, $now, $message);
        }
        [$inbox, $body, $id] = [$input->maybe('inbox'), $input->maybe('body'), $input->maybe('id')];
        [$agent, $rules] = [$input->text('agent'), self::rules($input)];
        $request = match ($part) {
            'deliver' => Outbox::delivery((string) $inbox, (string) $body, $rules->ids, $agent),
            'fetch' => Document::fetch((string) $id, $rules, $agent),
            default => throw new RuntimeException("no kind of case outbox/{$part}"),
        };

        return self::unsendable($request) ?? self::signed($request, $keyId, $key, $now, $message);
    }

    /**
     * The header fault of `request`, as a vector writes it, where it has one no client sends.
     *
     * @return array{error: string, at: int}|null
     */
    private static function unsendable(Request $request): ?array
    {
        $fault = $request->headers()->unsendable();

        return $fault === null ? null : ['error' => $fault->kind(), 'at' => $fault->at];
    }

    /**
     * `request` signed by the JWK `key`, by RFC 9421 where it is a `message`, as a vector writes it.
     *
     * @return array{ok: array<string, mixed>}
     */
    private static function signed(Request $request, string $keyId, mixed $key, string $now, bool $message): array
    {
        $private = Jwk::read(json_encode($key, JSON_THROW_ON_ERROR))->private()
            ?? throw new RuntimeException('the key is a private one');
        $clock = new StoppedClock(new DateTimeImmutable($now));
        $signed = $message
            ? Outbox::signMessage($request, $keyId, $private, $clock)
            : Outbox::sign($request, $keyId, $private, $clock);
        [$headers, $held] = [[], []];
        foreach ($signed->headers()->pairs() as [$name, $value]) {
            $headers[] = [$name, $value->expose()];
            if ($value->redacted() !== $value->expose()) {
                $held[] = $name;
            }
        }

        return ['ok' => [
            'method' => $signed->method->value,
            'url' => $signed->url()->expose(),
            'headers' => $headers,
            'held' => $held,
        ]];
    }
}
