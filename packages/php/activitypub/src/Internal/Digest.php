<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\Internal;

use Lunarlight\Bytes\Base64;
use Lunarlight\Http\Item;
use Lunarlight\Http\Structured;
use Lunarlight\Http\StructuredError;
use SensitiveParameter;

/**
 * A body's digest, as the `Digest` header of RFC 3230 writes it and as the `Content-Digest` of
 * RFC 9530 does, written and checked as `lunarlight-signature` writes and checks them.
 *
 * Why a digest does not name a body is one of `digest_mismatch`, `digest_unknown`,
 * `digest_too_long` and `digest_malformed`.
 *
 * @internal
 */
final class Digest
{
    /** The algorithms a digest an attacker may choose the body of is checked by: its key, and PHP's name. */
    private const array HASHES = ['sha-256' => 'sha256', 'sha-512' => 'sha512'];

    /** The `Digest` header naming `body` by SHA-256, such as `SHA-256=…`. */
    public static function field(#[SensitiveParameter] string $body): string
    {
        return 'SHA-256=' . base64_encode(hash('sha256', $body, true));
    }

    /**
     * Why the `Digest` header `field`, all its lines joined by `, `, does not name `body`, or
     * nothing where it does: it holds at most `most` bytes, at least one digest by an algorithm
     * that is checked, whose name is read in any case, and every such digest is the body's.
     */
    public static function check(
        #[SensitiveParameter]
        string $field,
        #[SensitiveParameter]
        string $body,
        int $most,
    ): ?string {
        if (\strlen($field) > $most) {
            return 'digest_too_long';
        }
        $checked = false;
        foreach (explode(',', $field) as $entry) {
            $trimmed = trim($entry, " \t");
            $at = strpos($trimmed, '=');
            if ($at === false) {
                return 'digest_malformed';
            }
            $hash = strtolower(substr($trimmed, 0, $at));
            if (isset(self::HASHES[$hash])) {
                $wrong = self::differs($hash, Base64::decoded(substr($trimmed, $at + 1)), $body);
                if ($wrong !== null) {
                    return $wrong;
                }
                $checked = true;
            }
        }

        return $checked ? null : 'digest_unknown';
    }

    /**
     * Why the `Content-Digest` header `field`, all its lines joined by `, `, does not name `body`,
     * or nothing where it does: it is a dictionary of at most `most` bytes, with at least one
     * digest by an algorithm that is checked, and every such digest is the body's.
     */
    public static function checkContent(
        #[SensitiveParameter]
        string $field,
        #[SensitiveParameter]
        string $body,
        int $most,
    ): ?string {
        if (\strlen($field) > $most) {
            return 'digest_too_long';
        }
        try {
            $members = Structured::dictionary($field);
        } catch (StructuredError) {
            return 'digest_malformed';
        }
        $checked = false;
        foreach ($members as $key => $member) {
            if (isset(self::HASHES[$key])) {
                $bytes = $member instanceof Item && $member->bare->kind === 'bytes' ? $member->bare->value() : null;
                $wrong = self::differs($key, \is_string($bytes) ? $bytes : null, $body);
                if ($wrong !== null) {
                    return $wrong;
                }
                $checked = true;
            }
        }

        return $checked ? null : 'digest_unknown';
    }

    /** Why `written`, a digest by `hash` or nothing where it cannot be read, is not `body`'s. */
    private static function differs(
        #[SensitiveParameter]
        string $hash,
        #[SensitiveParameter]
        ?string $written,
        #[SensitiveParameter]
        string $body,
    ): ?string {
        if ($written === null) {
            return 'digest_malformed';
        }

        return hash_equals(hash(self::HASHES[$hash], $body, true), $written) ? null : 'digest_mismatch';
    }
}
