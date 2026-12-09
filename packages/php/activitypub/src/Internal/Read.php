<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\Internal;

use Lunarlight\ActivityPub\ActivityPubError;
use Lunarlight\ActivityPub\Context;
use Lunarlight\ActivityPub\Limits;
use Lunarlight\ActivityPub\Media;
use Lunarlight\ActivityPub\Rules;
use Lunarlight\Bytes\Lists;
use Lunarlight\Json\Json;
use Lunarlight\Json\JsonError;
use Lunarlight\Json\JsonNumber;
use Lunarlight\Json\JsonObject;
use Lunarlight\Json\Limits as JsonLimits;
use Lunarlight\Json\Reason;
use SensitiveParameter;

/**
 * A document read within bounds, as plain JSON.
 *
 * ActivityPub's documents are JSON-LD, and no JSON-LD processor reads them here: a document is
 * read as the JSON it is written as, by the names Activity Streams gives its members, once it
 * names the Activity Streams context. That needs no fetch of a context and no expansion whose size
 * a stranger chooses.
 *
 * A document is read whole before anything is taken from it, so its size and its depth are
 * bounded, and one in which an object has a key twice is refused: two readers of it could each
 * keep a different one.
 *
 * @internal
 */
final class Read
{
    /** `body` read as a JSON object within `limits`, with no key written twice. */
    public static function object(#[SensitiveParameter] string $body, Limits $limits): JsonObject
    {
        // The bytes are held here, where a bound below zero holds no text too, so the JSON reader
        // never finds a text longer than its bound.
        if (\strlen($body) > $limits->mostBytes()) {
            throw new ActivityPubError('too_large');
        }
        $within = new JsonLimits()->bytes($limits->mostBytes())->depth(max(0, $limits->mostDepth()));
        try {
            $document = Json::parse($body, $within);
        } catch (JsonError $refused) {
            throw new ActivityPubError($refused->reason === Reason::TooDeep ? 'too_deep' : 'not_json');
        }
        if ($document->duplicates !== []) {
            throw new ActivityPubError('repeated');
        }
        $root = $document->root()->value();

        return $root instanceof JsonObject ? $root : throw new ActivityPubError('not_object');
    }

    /**
     * `body` read as an Activity Streams document within `rules`: an object that names the
     * Activity Streams context, or, where the rules assume it, names none.
     */
    public static function streams(#[SensitiveParameter] string $body, Rules $rules): JsonObject
    {
        $root = self::object($body, $rules->limits);
        $context = $root->member('@context');
        $named = static fn(
            #[SensitiveParameter]
            mixed $node,
        ): bool => $node === Media::STREAMS || $node === Media::STREAMS_HTTP;
        $holds = match (true) {
            !$root->has('@context') => $rules->context === Context::Assumed,
            \is_array($context) => Lists::any($context, $named),
            default => $named($context),
        };

        return $holds ? $root : throw new ActivityPubError('context');
    }

    /** The member `key` of `node`: nothing where it is missing or `null`, as JSON-LD reads a `null`. */
    public static function member(#[SensitiveParameter] mixed $node, #[SensitiveParameter] string $key): mixed
    {
        return $node instanceof JsonObject ? $node->member($key) : null;
    }

    /** The text of the member `key` of `node`, where it has one; refused where it is not a string. */
    public static function text(#[SensitiveParameter] mixed $node, #[SensitiveParameter] string $key): ?string
    {
        $found = self::member($node, $key);

        return $found === null || \is_string($found) ? $found : throw new ActivityPubError('shape');
    }

    /** The text of the member `key` of `node`, which it must have. */
    public static function required(#[SensitiveParameter] mixed $node, #[SensitiveParameter] string $key): string
    {
        return self::text($node, $key) ?? throw new ActivityPubError('missing');
    }

    /** The id `node` names: itself where it is a string, or its `id` where it is an object that has one. */
    public static function idOf(#[SensitiveParameter] mixed $node): ?string
    {
        $id = $node instanceof JsonObject ? $node->member('id') : $node;

        return \is_string($id) ? $id : null;
    }

    /** The id the member `key` of `node` names; refused where it is there and names no id. */
    public static function reference(#[SensitiveParameter] mixed $node, #[SensitiveParameter] string $key): ?string
    {
        $found = self::member($node, $key);
        if ($found === null) {
            return null;
        }

        return self::idOf($found) ?? throw new ActivityPubError('shape');
    }

    /** A count of the member `key` of `node`: a whole number from zero, as far as {@see Rules::MOST_COUNT}. */
    public static function count(#[SensitiveParameter] mixed $node, #[SensitiveParameter] string $key): ?int
    {
        $found = self::member($node, $key);
        if ($found === null) {
            return null;
        }
        $raw = $found instanceof JsonNumber ? $found->written : '';
        // Digits alone, and no more of them than the largest count has, before they are compared.
        $count = preg_match('/^[0-9]{1,16}\z/', $raw) === 1 ? (int) $raw : null;

        return $count !== null && $count <= Rules::MOST_COUNT ? $count : throw new ActivityPubError('shape');
    }

    /**
     * The strings `node`, a list, holds; refused where it is not a list of strings.
     *
     * @return list<string>
     */
    public static function strings(#[SensitiveParameter] mixed $node): array
    {
        if (!\is_array($node)) {
            throw new ActivityPubError('shape');
        }
        $strings = [];
        foreach ($node as $one) {
            $strings[] = \is_string($one) ? $one : throw new ActivityPubError('shape');
        }

        return $strings;
    }
}
