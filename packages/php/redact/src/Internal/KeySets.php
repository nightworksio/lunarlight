<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Internal;

/**
 * What the sets of keys that ship are made of.
 *
 * @internal
 */
final class KeySets
{
    /** Keys whose value is a credential. */
    public const array CREDENTIALS = [
        'authorization', 'proxy_authorization', 'cookie', 'set_cookie', 'x_api_key', 'api_key',
        'x_auth_token', 'auth_token', 'bearer_token', 'token', 'access_token', 'refresh_token',
        'id_token', 'session_token', 'password', 'passwd', 'passphrase', 'secret', 'client_secret',
        'webhook_secret', 'signing_secret', 'private_key', 'secret_key', 'signing_key', 'access_key',
        'secret_access_key', 'http_authorization', 'http_cookie', 'kek', 'dek', 'wrapped_kek',
        'wrapped_dek', 'master_kek', 'account_key', 'pwd', 'pass', 'x_amz_signature',
        'x_goog_signature',
    ];

    /**
     * What the name of a credential ends with, whatever it is for: `DB_PASSWORD`,
     * `githubToken`, `PGPASSWORD`. An ending and not a word within, so that
     * `max_tokens`, `csrf_token_name` and `API_KEY_FILE` are none.
     */
    public const array CREDENTIAL_ENDINGS = [
        '_password', '_passwd', '_pwd', '_wachtwoord', '_passphrase', '_secret', '_token',
        '_api_key', '_access_key', '_private_key', '_secret_key', '_signing_key',
    ];

    /**
     * The same, where the ending must be a word of its own: `DB_PASS` and `dbPass`,
     * and neither `bypass` nor `compass`.
     */
    public const array CREDENTIAL_LAST_WORDS = ['_pass'];

    /** Keys whose value is private content rather than a credential. */
    public const array PRIVATE_CONTENT = ['filename', 'original_filename', 'source_filename'];
}
