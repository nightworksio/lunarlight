<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use Lunarlight\Secret\Secret;
use SensitiveParameter;

/**
 * How an application server names itself to a push service (RFC 8292): a token signed with its
 * {@see VapidKey} for the push service's origin, and the `Authorization` value that carries it.
 *
 * Without it a push service takes a push from anyone who holds the endpoint; with it, a
 * subscription made with one application server's key takes pushes from that server alone.
 */
final class Vapid
{
    /** The longest a token may last, which RFC 8292 sets at a day. */
    public const int MOST_LIFETIME = 24 * 3600;

    /** How long a token lasts unless asked otherwise: half a day, well inside the most. */
    public const int LIFETIME = 12 * 3600;

    /** The most bytes a contact may have, far past any real address. */
    public const int MOST_SUBJECT_BYTES = 512;

    /** The most bytes a push service's origin may have, far past any real one. */
    public const int MOST_AUDIENCE_BYTES = 512;

    /** The header of every token: a JWT signed with ES256, the one algorithm RFC 8292 names. */
    public const string HEADER = '{"typ":"JWT","alg":"ES256"}';

    /** @internal What a mail contact starts with. */
    public const string MAILTO = 'mailto:';

    /** @internal What a web contact and an origin start with. */
    public const string HTTPS = 'https://';

    /** The characters a URI holds unencoded besides letters and digits. */
    private const string UNENCODED = "-._~:/?#[]@!$&'()*+,;=%";

    /**
     * The token of `claims`, signed by `sign` with `key` under ES256. It is a bearer's credential
     * for a day at most, so it is answered as a secret.
     *
     * @param callable(Algorithm, SharedKey|PrivateKey, string): string $sign the signature of a
     *                                                                        message, as an
     *                                                                        implementation of the
     *                                                                        ports makes it; what it
     *                                                                        throws is thrown
     */
    public static function token(callable $sign, VapidKey $key, Claims $claims): Secret
    {
        return Jws::sign($sign, Algorithm::EcdsaP256Sha256, $key->private(), self::HEADER, $claims->payload());
    }

    /**
     * The `Authorization` value that carries `token` and names `key`'s public half: `vapid t=`, the
     * token, `, k=` and the key, as RFC 8292's section 3 writes it. It is a secret, as the token is.
     */
    public static function authorization(Secret $token, VapidKey $key): Secret
    {
        return Secret::of("vapid t={$token->expose()}, k={$key->applicationServerKey()}");
    }

    /**
     * @internal The host at the start of `rest`, up to a path, query or fragment, where there is
     * one and it holds no login.
     */
    public static function host(#[SensitiveParameter] string $rest): ?string
    {
        $host = substr($rest, 0, strcspn($rest, '/?#'));

        return $host === '' || str_contains($host, '@') ? null : $host;
    }

    /** @internal Whether every byte of `text` is one a URI holds unencoded. */
    public static function unencoded(#[SensitiveParameter] string $text): bool
    {
        return strspn($text, self::UNENCODED . 'abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789')
            === \strlen($text);
    }
}
