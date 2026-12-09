<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\WebFinger;

use Lunarlight\ActivityPub\ActivityPubError;
use Lunarlight\ActivityPub\Limits;
use Lunarlight\ActivityPub\Media;
use Lunarlight\Bytes\Form;
use Lunarlight\Http\Request;
use Lunarlight\Secret\SecretText;
use SensitiveParameter;

/**
 * WebFinger (RFC 7033): an account such as `alice@social.example` asked of its host, and the
 * answer, a JRD, read and written.
 *
 * An account is found on the host its name ends in, and the answer names the actor's id by its
 * `self` link. The answer may come from a host other than the actor's own, as where an account is
 * named by its owner's domain and served by another, so nothing here holds the two to one origin:
 * the actor's document is fetched next, and its id must be the URL it is fetched from.
 */
final class WebFinger
{
    /** Where a host answers WebFinger. */
    public const string WELL_KNOWN = '/.well-known/webfinger';

    /**
     * The request asking the host of `resource` about it, for the links of `rels` alone where any
     * are named, saying it is sent by `agent`, and reading no more of the answer than `limits`
     * read.
     *
     * @param list<string> $rels
     */
    public static function request(
        Resource $resource,
        #[SensitiveParameter]
        array $rels,
        #[SensitiveParameter]
        string $agent,
        Limits $limits = new Limits(),
    ): Request {
        $query = implode('&', [
            'resource=' . self::formed($resource->uri()),
            ...array_map(static fn(string $rel): string => 'rel=' . self::formed($rel), $rels),
        ]);

        return new Request(
            'GET',
            "https://{$resource->host}" . self::WELL_KNOWN . "?{$query}",
            [['Accept', SecretText::of(Media::JRD_JSON)], ['User-Agent', SecretText::of($agent)]],
            mostBytes: $limits->bytes,
        );
    }

    /**
     * What a request to {@see WebFinger::WELL_KNOWN} with the query `query` asks: its resource,
     * and the relations of the links it asks for, none where it asks for every link. One that
     * names no resource is refused as `missing`, and one that names one more than once, or one
     * {@see Resource::parse()} refuses, as `bad_resource`.
     *
     * @return array{Resource, list<string>}
     */
    public static function asked(#[SensitiveParameter] string $query): array
    {
        $resources = [];
        $rels = [];
        foreach (Form::fields($query) as [$key, $value]) {
            if ($key === 'resource') {
                $resources[] = $value;
            } elseif ($key === 'rel') {
                $rels[] = $value;
            }
        }

        return match (\count($resources)) {
            0 => throw new ActivityPubError('missing'),
            1 => [Resource::parse($resources[0]), $rels],
            default => throw new ActivityPubError('bad_resource'),
        };
    }

    /**
     * `text` as a form writes it in a query: each byte but a letter, a digit and `*-._` escaped,
     * and a space as `+`.
     */
    private static function formed(#[SensitiveParameter] string $text): string
    {
        return str_replace('%2A', '*', urlencode($text));
    }
}
