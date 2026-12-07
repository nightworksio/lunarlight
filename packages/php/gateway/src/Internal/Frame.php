<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Internal;

use Lunarlight\Bytes\Pcre;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Gateway\GatewayError;
use Lunarlight\Gateway\Kind;
use Lunarlight\Gateway\Limits;
use Lunarlight\Json\Document;
use Lunarlight\Json\Json;
use Lunarlight\Json\JsonError;
use Lunarlight\Json\Limits as JsonLimits;
use Lunarlight\Json\Node;
use Lunarlight\Json\Reason;
use SensitiveParameter;

/**
 * A frame read as one JSON object, as the Rust crate reads one through `lunarlight-json`, and the
 * JSON a frame is written in.
 *
 * @internal
 */
final class Frame
{
    /**
     * `text` read as one JSON value within `bytes` bytes and `depth` arrays and objects inside each
     * other.
     *
     * @throws GatewayError {@see Kind::TooLarge}, {@see Kind::TooDeep} or {@see Kind::Unreadable}, at the byte where it is wrong
     */
    public static function parse(#[SensitiveParameter] string $text, int $bytes, int $depth): Document
    {
        try {
            return Json::parse($text, new JsonLimits($bytes, $depth));
        } catch (JsonError $error) {
            $kind = match ($error->reason) {
                Reason::TooLarge => Kind::TooLarge,
                Reason::TooDeep => Kind::TooDeep,
                default => Kind::Unreadable,
            };

            throw new GatewayError($kind, offset: $error->at);
        }
    }

    /**
     * `text` read as one JSON object within `limits`, no member of which, at any depth, is named
     * twice.
     *
     * A member named twice is read as the first by some readers and the last by others, so a frame
     * that has one means two things, and is refused.
     *
     * @throws GatewayError where it is not JSON, is larger or deeper than `limits`, names a member twice, or is no object
     */
    public static function read(#[SensitiveParameter] string $text, Limits $limits): Node
    {
        $document = self::parse($text, $limits->bytes, $limits->depth);
        $repeated = $document->duplicates[0] ?? null;
        if ($repeated !== null) {
            throw new GatewayError(Kind::Repeated, offset: $repeated[1][0]);
        }
        $root = $document->root();
        if ($root->kind !== 'object') {
            throw new GatewayError(Kind::Malformed, offset: 0);
        }

        return $root;
    }

    /** The member `key` of `object`, where it is an object that has one. */
    public static function member(?Node $object, #[SensitiveParameter] string $key): ?Node
    {
        $found = null;
        foreach ($object?->kind === 'object' ? $object->children : [] as $member) {
            if ($member->key?->name === $key) {
                $found = $member;
            }
        }

        return $found;
    }

    /**
     * What a member that may be missing or `null` holds, read by `read`: null where it is missing
     * or `null`.
     *
     * @template T
     *
     * @param callable(Node): (T|null) $read
     *
     * @return T|null
     *
     * @throws GatewayError {@see Kind::Malformed} at the member where `read` finds it of another type
     */
    public static function optional(Node $object, #[SensitiveParameter] string $key, callable $read): mixed
    {
        $node = self::member($object, $key);
        if ($node === null || $node->kind === 'null') {
            return null;
        }

        return $read($node) ?? throw new GatewayError(Kind::Malformed, offset: $node->span[0]);
    }

    /**
     * A whole number as JSON writes one, digits alone, where a PHP int holds it: no more than
     * 2^63 − 1, where Rust reads up to 2^64 − 1.
     */
    public static function count(?Node $node): ?int
    {
        $written = $node?->kind === 'number' ? $node->said : null;
        if (!\is_string($written) || !ctype_digit($written)) {
            return null;
        }
        $digits = ltrim($written, '0');
        $most = (string) PHP_INT_MAX;
        if (\strlen($digits) > \strlen($most) || (\strlen($digits) === \strlen($most) && strcmp($digits, $most) > 0)) {
            return null;
        }

        return (int) $written;
    }

    /** What `node` says, where it is a string. */
    public static function text(?Node $node): ?string
    {
        return $node?->kind === 'string' && \is_string($node->said) ? $node->said : null;
    }

    /** What `node` says, where it is a bool. */
    public static function bool(?Node $node): ?bool
    {
        return $node?->kind === 'bool' && \is_bool($node->said) ? $node->said : null;
    }

    /** The text `node` is written as in `text`, or `null` where there is none. */
    public static function raw(#[SensitiveParameter] string $text, ?Node $node): string
    {
        return $node === null ? 'null' : substr($text, $node->span[0], $node->span[1] - $node->span[0]);
    }

    /**
     * `text`, written as a JSON string, quotes included: a quote, a backslash and a control
     * character escaped, as RFC 8259 asks, and everything else as it is. A piece that is not UTF-8,
     * which Rust's text cannot hold, is written as U+FFFD, so the frame stays JSON.
     */
    public static function quoted(#[SensitiveParameter] string $text): string
    {
        return '"' . Pcre::replacedBy('/["\\\\\x00-\x1f]/', self::escape(...), Utf8::lossy($text)) . '"';
    }

    /** @param array<int|string, string> $found */
    private static function escape(#[SensitiveParameter] array $found): string
    {
        return match ($found[0]) {
            '"' => '\"',
            '\\' => '\\\\',
            "\n" => '\n',
            "\r" => '\r',
            "\t" => '\t',
            default => \sprintf('\u%04x', \ord($found[0])),
        };
    }

    /** `text` without JSON's space at either end. */
    public static function trimmed(#[SensitiveParameter] string $text): string
    {
        return trim($text, " \t\n\r");
    }
}
