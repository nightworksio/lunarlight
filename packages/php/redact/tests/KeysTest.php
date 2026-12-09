<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Tests;

use Lunarlight\Redact\Keys;
use Lunarlight\Secret\Withholder;
use PHPUnit\Framework\TestCase;

final class KeysTest extends TestCase
{
    public function testAKeyIsFoundHoweverItIsSpelled(): void
    {
        foreach (['client_secret', 'Client-Secret', 'clientSecret', 'CLIENT SECRET'] as $key) {
            self::assertSame('client_secret', self::entry(Keys::credentials(), $key), $key);
        }
    }

    public function testANamedKeyIsTheWholeKey(): void
    {
        foreach (['client', 'secret_santa', 'mail.username', 'tokens', ''] as $key) {
            self::assertNull(self::entry(Keys::credentials(), $key), $key);
        }
    }

    public function testACredentialIsKnownByHowItsKeyEnds(): void
    {
        foreach ([
            'DB_PASSWORD' => '_password',
            'dbPassword' => '_password',
            'PGPASSWORD' => '_password',
            'GITHUB_TOKEN' => '_token',
            'AWS_SECRET_ACCESS_KEY' => '_access_key',
            'stripe_secret_key' => '_secret_key',
            'DB_PASS' => '_pass',
            'dbPass' => '_pass',
            'smtppass' => '_pass',
            'db-_pass' => '_pass',
            'password' => 'password',
        ] as $key => $entry) {
            self::assertSame($entry, self::entry(Keys::credentials(), $key), $key);
        }
        foreach (['max_tokens', 'API_KEY_FILE', 'public_key', 'bypass', 'compass', 'BYPASS', 'a pass-'] as $key) {
            self::assertNull(self::entry(Keys::credentials(), $key), $key);
        }
    }

    public function testTheSetsHoldDifferentThingsAndGoTogether(): void
    {
        self::assertNull(self::entry(Keys::credentials(), 'file_name'));
        self::assertNull(self::entry(Keys::privateContent(), 'token'));

        $both = Keys::credentials()->and(Keys::privateContent());
        self::assertSame('original_filename', self::entry($both, 'original-filename'));
        self::assertSame('token', self::entry($both, 'token'));
    }

    public function testSettingsAreReadByTheWordsInTheirNames(): void
    {
        foreach ([
            'mail.password' => 'pass',
            'sync.relay_credentials' => 'credential',
            'APP_KEY' => 'key',
            'app.previous_keys' => 'key',
            'keyboard.layout' => 'key',
            'USER' => 'user',
            'SESSION_ID' => 'session',
            'AUTH_MODE' => 'auth',
            'qbt_sid' => 'sid',
            'SID' => 'sid',
            'app.kind' => null,
            'INSIDE' => null,
            'PHPSESSID' => 'phpsessid',
        ] as $key => $entry) {
            self::assertSame($entry, self::entry(Keys::settings(), $key), $key);
        }
    }

    public function testSettingsAreTheWithholdersSettings(): void
    {
        foreach ([
            'USER', 'SESSION_ID', 'AUTH_MODE', 'keyboard.layout', 'token_count', 'qbt_sid', 'php.sid', 'SID',
            'INSIDE', 'SIDE_PANEL', 'PHPSESSID', 'DATA_ROOT', 'TZ', 'app.kind', '', 'bearer', 'X-Cookie-Name',
            'PRIVATE_KEY_PATH', 'émile_token', 'ésid', 'TO_KEN', 'P-ASS', 'SE CRET', 'S_ID', 'MYAPP_PASS',
        ] as $key) {
            self::assertSame(Withholder::isSecret($key), self::entry(Keys::settings(), $key) !== null, $key);
        }
    }

    public function testTheFirstEntryIsTheOneThatCounts(): void
    {
        $keys = Keys::none()->named('a')->ending('b')->named('xb', 'a', 'yb')->ending('yb', 'a');
        self::assertSame(0, $keys->position('a'));
        self::assertSame(1, $keys->position('xb'));
        self::assertSame(1, $keys->position('yb'));
        self::assertSame(6, $keys->position('xa'));
        self::assertSame(1, Keys::none()->named('yb')->ending('b')->position('xb'));
        self::assertSame(0, Keys::none()->named('yb')->ending('b')->position('yb'));
    }

    public function testABlankEntryIsNoEntry(): void
    {
        $keys = Keys::none()->holding('', '_')->ending(' ')->named('-', 'a');
        self::assertSame(['a'], $keys->written);
        self::assertNull($keys->position('anything'));
    }

    private static function entry(Keys $keys, string $key): ?string
    {
        $position = $keys->position($key);

        return $position === null ? null : $keys->written[$position];
    }
}
