<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Secret\SecretText;
use SensitiveParameter;

/**
 * A document fetched by its id, as a request, and the server's answer read.
 *
 * The request reaches whatever host the id names, which a stranger chose, so send it through a
 * client that reaches only public addresses.
 */
final class Fetch
{
    /**
     * The request for the document `id` names: a `GET` of the id without its fragment, asking
     * for ActivityPub JSON, saying it is sent by `agent`, and reading no more of the answer than
     * `rules` read of a document. An id the rules do not take is refused as `bad_id`.
     */
    public static function request(
        #[SensitiveParameter]
        string $id,
        Rules $rules,
        #[SensitiveParameter]
        string $agent,
    ): Request {
        if ($rules->ids->origin($id) === null) {
            throw new ActivityPubError('bad_id');
        }

        return new Request(
            'GET',
            Ids::documentOf($id),
            [['Accept', SecretText::of(Media::ACTIVITY_JSON)], ['User-Agent', SecretText::of($agent)]],
            mostBytes: $rules->limits->mostBytes(),
        );
    }

    /**
     * The body of `response`, the answer to a {@see Fetch::request()}, where it is a document:
     * refused as `status` where it did not succeed, `not_activity_json` where it is of another
     * media type, and `too_large` where it is longer than the request read. Its `Content-Type` is
     * read as `rules` say.
     */
    public static function answered(#[SensitiveParameter] Response $response, Rules $rules = new Rules()): string
    {
        if (!$response->succeeded()) {
            throw new ActivityPubError('status', $response->status);
        }
        if (!Media::isActivityJson($response->header('content-type'), $rules->media)) {
            throw new ActivityPubError('not_activity_json');
        }

        return $response->body() ?? throw new ActivityPubError('too_large');
    }
}
