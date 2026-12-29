<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use Lunarlight\ActivityPub\Ids;
use Lunarlight\ActivityPub\Inbox;
use Lunarlight\ActivityPub\Outbox;
use Lunarlight\ActivityPub\Signed;
use Lunarlight\Crypto\Jwk;
use Lunarlight\Crypto\PrivateKey;
use Lunarlight\Http\Headers;
use Lunarlight\Http\Request;
use RuntimeException;

/**
 * One actor of a server and what it sends, for the tests of `Lunarlight\ActivityPub\`: Ana of
 * `social.example`, whose key is RFC 8037's Ed25519 example, and her follow of Bo, delivered to
 * the inbox of `inbox.example` and signed with that key.
 */
final class Federated
{
    /** Ana's id. */
    public const string ACTOR = 'https://social.example/users/ana';

    /** The id of Ana's key. */
    public const string KEY_ID = self::ACTOR . '#main-key';

    /** The inbox her follow is delivered to, and the host it serves. */
    public const string INBOX = 'https://inbox.example/inbox';

    public const string HOST = 'inbox.example';

    /** RFC 8037's Ed25519 example key, section A.1, whose private half no object may show. */
    public const string PRIVATE = 'nWGxne_9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A';

    public const string PEM = "-----BEGIN PUBLIC KEY-----\n"
        . "MCowBQYDK2VwAyEA11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=\n-----END PUBLIC KEY-----\n";

    /** Her follow of Bo. */
    public const string FOLLOW = '{"@context":"https://www.w3.org/ns/activitystreams",'
        . '"id":"https://social.example/users/ana#follows/1","type":"Follow",'
        . '"actor":"https://social.example/users/ana","object":"https://inbox.example/users/bo"}';

    /** Her own document, which lists her key. */
    public static function actor(): string
    {
        return json_encode([
            '@context' => ['https://www.w3.org/ns/activitystreams', 'https://w3id.org/security/v1'],
            'id' => self::ACTOR,
            'type' => 'Person',
            'preferredUsername' => 'ana',
            'name' => 'Ana',
            'inbox' => self::ACTOR . '/inbox',
            'outbox' => self::ACTOR . '/outbox',
            'followers' => self::ACTOR . '/followers',
            'following' => self::ACTOR . '/following',
            'endpoints' => ['sharedInbox' => 'https://social.example/inbox'],
            'publicKey' => ['id' => self::KEY_ID, 'owner' => self::ACTOR, 'publicKeyPem' => self::PEM],
        ], JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES);
    }

    /** Her key. */
    public static function key(): PrivateKey
    {
        $jwk = Jwk::read(json_encode([
            'kty' => 'OKP',
            'crv' => 'Ed25519',
            'd' => self::PRIVATE,
            'x' => '11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo',
        ], JSON_THROW_ON_ERROR));

        return $jwk->private() ?? throw new RuntimeException('the key is a private one');
    }

    /** Her follow, delivered to the inbox and signed with her key at the time PHP's clock tells. */
    public static function delivered(): Request
    {
        $request = Outbox::delivery(self::INBOX, self::FOLLOW, new Ids(), 'app/1.0');

        return Outbox::sign($request, self::KEY_ID, self::key());
    }

    /** The headers of `request` as the inbox receives them, with the `Host` a client adds. */
    public static function received(Request $request): Headers
    {
        $pairs = [['Host', self::HOST]];
        foreach ($request->headers()->pairs() as [$name, $value]) {
            $pairs[] = [$name, $value->expose()];
        }

        return Headers::received($pairs);
    }

    /** Her follow as the inbox receives it, checked as the inbox demands at the time PHP's clock tells. */
    public static function signed(): Signed
    {
        $request = self::delivered();

        $inbox = new Inbox(self::HOST);

        return $inbox->check('POST', '/inbox', self::received($request), $request->payload()->expose());
    }
}
