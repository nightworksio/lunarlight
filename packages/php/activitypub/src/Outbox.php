<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

use Lunarlight\ActivityPub\Internal\Date;
use Lunarlight\ActivityPub\Internal\Digest;
use Lunarlight\ActivityPub\Internal\Url;
use Lunarlight\Bytes\Text;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Clock\Clock;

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
    public const int MOST_ANSWER = 65_536;

    /** The longest `Retry-After` read as a number of seconds. */
    private const int MOST_SECONDS = 64;

    /**
     * The request delivering `activity`, an activity's JSON, to `inbox`, saying it is sent by
     * `agent`, still to be {@see Outbox::sign()}ed. An `inbox` that is no id `ids` take is
     * refused as `bad_id`, so that nothing is delivered to an inbox a follower's document could
     * not have named.
     */
    public static function delivery(string $inbox, string $activity, Ids $ids, string $agent): Request
    {
        if ($ids->origin($inbox) === null) {
            throw new ActivityPubError('bad_id');
        }

        return new Request(
            'POST',
            $inbox,
            [['Content-Type', Media::ACTIVITY_JSON], ['User-Agent', $agent]],
            $activity,
            self::MOST_ANSWER,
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
    public static function sign(Request $request, string $keyId, SigningKey $key, Clock $clock): Request
    {
        $now = $clock->now();
        $split = Url::canonical($request->url, true, true) ?? throw new ActivityPubError('bad_id');
        $name = $key->kind() === 'rsa' ? 'rsa-sha256' : 'hs2019';
        $dated = $request->replacing('Date', Date::written($now));
        $covered = ['(request-target)', 'host', 'date'];
        if ($dated->body !== '') {
            $dated = $dated->replacing('Digest', Digest::field($dated->body));
            $covered[] = 'digest';
            if ($dated->header('content-type') !== null) {
                $covered[] = 'content-type';
            }
        }
        $signing = $dated->replacing('Host', Ids::authority($split))->headers;
        // A header that cannot be written is found before anything is signed.
        Presented::header($keyId, $name, $covered, '');
        $signature = $key->sign(Presented::stringOf($covered, $name, $dated->method, $dated->url, $signing));

        return $dated->replacing('Signature', Presented::header($keyId, $name, $covered, $signature));
    }

    /**
     * What `response`, an inbox's answer to a delivery, means: a success is delivered, `410`
     * gone, a timeout, a rate limit or a server's fault to be tried again, and any other status
     * refused.
     */
    public static function outcome(Response $response): Outcome
    {
        $status = $response->status;

        return match (true) {
            $response->succeeded() => Outcome::delivered(),
            $status === 410 => Outcome::gone(),
            \in_array($status, [408, 425, 429], true) || ($status >= 500 && $status <= 599) => Outcome::later(self::retryAfter($response)),
            default => Outcome::refused($status),
        };
    }

    /**
     * How many seconds the `Retry-After` of `response` asks to wait: the seconds it names,
     * decimal digits with a fraction where a service writes one, or the time from the response's
     * `Date` to the date it names, where that is not before it.
     */
    public static function retryAfter(Response $response): ?float
    {
        $value = Request::all($response->headers, 'retry-after')[0] ?? null;
        if ($value === null || !Utf8::is($value)) {
            return null;
        }
        $after = Text::trimmed($value);
        $seconds = trim($after, " \t");
        if (preg_match('/^[0-9]+(?:\.[0-9]+)?$/D', $seconds) === 1) {
            // A wait past what a duration holds is no wait.
            $wait = (float) $seconds;

            return \strlen($seconds) <= self::MOST_SECONDS && $wait < 2 ** 64 ? $wait : null;
        }
        $sent = Request::all($response->headers, 'date')[0] ?? null;
        $from = $sent === null ? null : Date::http($sent);
        $at = Date::http($after);

        return $from === null || $at === null || $at < $from ? null : ($at - $from) / 1000.0;
    }
}
