<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

use Lunarlight\ActivityPub\Internal\Date;
use Lunarlight\ActivityPub\Internal\Digest;
use Lunarlight\Bytes\Lists;
use Lunarlight\Clock\Clock;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Http\Url;
use Lunarlight\Secret\SecretText;
use SensitiveParameter;

/**
 * An activity delivered to an inbox, as a signed request, and what the inbox's answer means.
 *
 * A delivery is signed as every server's inbox checks one: the `Signature` header of the draft
 * RFC 9421 came of, over the request's target, its `Host`, its `Date`, its `Digest` and its
 * `Content-Type`. An RSA key names its algorithm `rsa-sha256`, which every server reads; any other
 * key names `hs2019`, which leaves the algorithm to what the inbox knows of the key.
 *
 * The `Host` a signature covers is the authority of the request's URL, so the request is sent
 * without one and the client writes it from the URL, as every client does.
 */
final class Outbox
{
    /** The most bytes of an inbox's answer read: only its status and its headers are used. */
    public const int MOST_ANSWER_BYTES = 65_536;

    /**
     * The request delivering `activity`, an activity's JSON, to `inbox`, saying it is sent by
     * `agent`, still to be {@see Outbox::sign()}ed. An `inbox` that is no id `ids` take is
     * refused as `bad_id`, so that nothing is delivered to an inbox a follower's document could
     * not have named.
     */
    public static function delivery(
        #[SensitiveParameter]
        string $inbox,
        #[SensitiveParameter]
        string $activity,
        Ids $ids,
        #[SensitiveParameter]
        string $agent,
    ): Request {
        if ($ids->origin($inbox) === null) {
            throw new ActivityPubError('bad_id');
        }

        return new Request(
            'POST',
            $inbox,
            [['Content-Type', SecretText::of(Media::ACTIVITY_JSON)], ['User-Agent', SecretText::of($agent)]],
            $activity,
            self::MOST_ANSWER_BYTES,
        );
    }

    /**
     * `request` signed by `key`, whose id is `keyId`, dated the time `clock` tells: with its
     * `Date`, with the `Digest` of its body where it has one, and with its `Signature` over its
     * target, its host, its date, and its digest and its `Content-Type` where it has a body.
     *
     * A `GET` is signed the same way, over its target, its host and its date, as a server that
     * answers only signed fetches asks. A request whose URL is not one an id may be, with plain
     * HTTP and a port taken, is refused as `bad_id`.
     */
    public static function sign(
        Request $request,
        #[SensitiveParameter]
        string $keyId,
        SigningKey $key,
        Clock $clock,
    ): Request {
        $now = $clock->now();
        $url = Url::parse($request->url->expose());
        if ($url === null || $url->host() === '') {
            throw new ActivityPubError('bad_id');
        }
        $name = $key->kind() === 'rsa' ? 'rsa-sha256' : 'hs2019';
        $dated = $request->replacing('Date', SecretText::of(Date::written($now)));
        $covered = ['(request-target)', 'host', 'date'];
        $body = $dated->exposedBody() ?? '';
        if ($body !== '') {
            $dated = $dated->replacing('Digest', SecretText::of(Digest::field($body)));
            $covered[] = 'digest';
            if ($dated->header('content-type') !== null) {
                $covered[] = 'content-type';
            }
        }
        $signing = Lists::map(
            static fn(#[SensitiveParameter] array $header): array => [$header[0], $header[1]->expose()],
            $dated->replacing('Host', SecretText::of(Ids::authorityOf($url)))->headers,
        );
        $header = Presented::header($keyId, $name, $covered);
        $signature = $key->sign(Presented::stringOf($covered, $name, $dated->method, $url->href(), $signing));

        return $dated->replacing('Signature', SecretText::of(Presented::signed($header, $signature)));
    }

    /**
     * What `response`, an inbox's answer to a delivery, means: a success is delivered, `410`
     * gone, a timeout, a rate limit or a server's fault to be tried again, and any other status
     * refused.
     */
    public static function outcome(#[SensitiveParameter] Response $response): Outcome
    {
        $status = $response->status;

        return match (true) {
            $response->succeeded() => Outcome::delivered(),
            $status === 410 => Outcome::gone(),
            \in_array($status, [408, 425, 429], true)
                || ($status >= 500 && $status <= 599) => Outcome::later($response->retryAfter()),
            default => Outcome::refused($status),
        };
    }
}
