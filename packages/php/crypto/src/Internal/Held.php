<?php

declare(strict_types=1);

namespace Lunarlight\Crypto\Internal;

use Lunarlight\Crypto\Base64Url;
use Lunarlight\Crypto\KeyError;
use Lunarlight\Crypto\Reason;
use Lunarlight\Secret\Secret;

/**
 * A secret of a fixed number of bytes, read from its bytes or from base64url, named after the
 * secret it was read from.
 *
 * @internal
 */
final class Held
{
    /**
     * `secret`, where it holds `length` bytes, or the bytes it writes in base64url without padding
     * where `written` says it is so written.
     *
     * @throws KeyError as `encoding` where it is not base64url, and as `invalid` where the bytes
     *                  are another number, naming the secret
     */
    public static function read(Secret $secret, int $length, bool $written): Secret
    {
        $bytes = $secret->expose();
        if ($written) {
            $bytes = Base64Url::decoded($bytes) ?? throw new KeyError(Reason::Encoding, $secret->name);
        }
        if (\strlen($bytes) !== $length) {
            throw new KeyError(Reason::Invalid, $secret->name);
        }

        return $secret->name === null ? Secret::of($bytes) : Secret::named($secret->name, $bytes);
    }
}
