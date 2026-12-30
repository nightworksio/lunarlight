<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use DateTimeImmutable;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\Remembered;
use Lunarlight\Tests\Support\Stopped;
use Lunarlight\Tests\Support\Vector;
use Lunarlight\Tests\Support\VectorsTestCase;
use Lunarlight\OpenId\Refused as TokenRefused;
use Lunarlight\Webhook\BotFramework;
use Lunarlight\Webhook\Jwks;
use Lunarlight\Webhook\Key;
use Lunarlight\Webhook\OpenId;
use Lunarlight\Webhook\Refused;
use Lunarlight\Webhook\Scheme;
use Lunarlight\Webhook\Sent;
use Lunarlight\Webhook\Signer;
use Lunarlight\Webhook\Unsigned;
use Lunarlight\Webhook\Verified;
use Lunarlight\Webhook\Verifier;
use RuntimeException;

/**
 * Every vector under `vectors/webhook/`, answered by the extension's classes as the crate's own
 * runner answers it. An ID token of `id-token/` is checked by `openid`'s `Rules`, made a delivery
 * by `Verified::ofToken` and taken once against the ids its input has seen; a token `openid`
 * refuses answers its refusal. A vector of `sign/` is signed by the extension's
 * `Signer`, and answers its headers or the reason it is not signed. A vector of an `endorsement`
 * answers the keys of the Bot Framework's set `BotFramework::endorsement` sorts, endorsed for the
 * channel or passed over. A delivery's `tolerance` and `most_signatures` are given to its
 * `Scheme`. What an input holds is in `vectors/webhook/README.md`.
 */
final class WebhookVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'webhook';

    protected function answer(Input $input): array
    {
        if ($input->has('sign')) {
            return self::signing($input->object('sign'));
        }
        if ($input->has('endorsement')) {
            return self::endorsement($input->object('endorsement'));
        }
        $headers = [];
        foreach ($input->list('headers') as $header) {
            self::assertIsArray($header);
            [$name, $value] = $header;
            self::assertIsString($name);
            self::assertIsString($value);
            $headers[$name][] = $value;
        }
        $now = new DateTimeImmutable($input->text('now'));
        // A token is read without the body it came with, which is read all the same.
        $body = $input->maybe('body') ?? base64_decode($input->maybe('body_base64') ?? '', true);
        self::assertIsString($body);
        try {
            $verified = match (true) {
                $input->has('id_token') => self::idToken($input->object('id_token'), new Stopped($now)),
                $input->has('openid') => self::openId($input->object('openid'), $headers, new Stopped($now)),
                $input->has('bot_framework') => self::botFramework(
                    $input->object('bot_framework'),
                    $headers,
                    new Stopped($now),
                ),
                default => self::signed($input, $headers, $body, new Stopped($now)),
            };
            if ($input->has('seen')) {
                $verified = $verified->once(new Remembered(...$input->texts('seen')), $now);
            }
        } catch (Refused|TokenRefused $refused) {
            $timing = $refused->timing === null ? [] : ['timing' => $refused->timing->value];

            return ['error' => $refused->reason->value, ...$timing];
        }

        return ['ok' => [
            'proof' => $verified->proof->value,
            'id' => $verified->id,
            'key' => $verified->key,
            'digest' => $verified->digest,
        ]];
    }

    /**
     * The headers the extension signs the delivery a vector of `sign/` describes with, each as its
     * name and its value, or why it is not signed.
     *
     * @return array<string, mixed>
     */
    private static function signing(Input $given): array
    {
        $key = $given->object('key');
        $vendor = $given->maybe('vendor');
        $scheme = $vendor === null ? self::scheme($given->object('scheme')) : Scheme::vendor($vendor);
        $body = $given->maybe('body') ?? base64_decode($given->maybe('body_base64') ?? '', true);
        self::assertIsString($body);
        $method = $given->maybe('method');
        $url = $given->maybe('url');
        $signer = new Signer($scheme, new Key($key->text('secret'), $key->maybe('id')));
        try {
            $headers = $signer->sign(
                $body,
                new DateTimeImmutable($given->text('at')),
                $given->maybe('id'),
                $method === null || $url === null ? null : new Sent($method, $url),
            );
        } catch (Unsigned $unsigned) {
            return ['error' => $unsigned->reason->value];
        }
        $written = [];
        foreach ($headers as $name => $value) {
            $written[] = [(string) $name, $value];
        }

        return ['ok' => $written];
    }

    /**
     * The ids of the keys of the Bot Framework's set endorsed for the channel, and of those passed
     * over, or why the set is refused.
     *
     * @return array<string, mixed>
     */
    private static function endorsement(Input $given): array
    {
        $channel = $given->text('channel');
        try {
            $endorsement = BotFramework::endorsement(Jwks::read(Vector::json($given->any('jwks'))), $channel);
        } catch (Refused $refused) {
            return ['error' => $refused->reason->value];
        }
        foreach ($endorsement->passedOver as $id) {
            self::assertTrue($endorsement->passesOver($id));
        }
        foreach ($endorsement->endorsed as $id) {
            self::assertFalse($id !== null && $endorsement->passesOver($id));
        }

        return ['ok' => ['endorsed' => $endorsement->endorsed, 'passed_over' => $endorsement->passedOver]];
    }

    /** @param array<string, list<string>> $headers */
    private static function signed(Input $input, array $headers, string $body, Stopped $clock): Verified
    {
        $keys = array_map(
            static fn(Input $key): Key => new Key($key->text('secret'), $key->maybe('id')),
            $input->objects('keys'),
        );
        $method = $input->maybe('method');
        $url = $input->maybe('url');
        $sent = $method === null || $url === null ? null : new Sent($method, $url);
        $vendor = $input->maybe('vendor');
        $scheme = $vendor === null ? self::scheme($input->object('scheme')) : Scheme::vendor($vendor);
        if ($input->has('tolerance')) {
            $scheme = $scheme->withTolerance($input->real('tolerance'));
        }
        if ($input->has('most_signatures')) {
            $scheme = $scheme->withMostSignatures($input->real('most_signatures'));
        }

        return new Verifier($scheme, ...$keys)->verify($headers, $body, $sent, $clock);
    }

    private static function scheme(Input $scheme): Scheme
    {
        $header = $scheme->text('header');

        return match ($scheme->text('kind')) {
            'body' => Scheme::body($header, $scheme->text('prefix'), $scheme->text('hash'), $scheme->text('encoding')),
            'stamped' => Scheme::stamped($header, $scheme->maybe('label') ?? 'v1'),
            'token' => Scheme::token($header),
            default => throw new RuntimeException('that is no scheme'),
        };
    }

    /** @param array<string, list<string>> $headers */
    private static function openId(Input $given, array $headers, Stopped $clock): Verified
    {
        // Made before the keys are read, which may refuse them before the token is asked about.
        $expected = OpenId::google($given->text('audience'), $given->text('email'));

        return $expected->verify($headers, Jwks::read(Vector::json($given->any('jwks'))), $clock);
    }

    /**
     * The token the Bot Framework sent with an activity, held to its cloud's rules for the bot with the keys
     * endorsed for the channel.
     *
     * @param array<string, list<string>> $headers
     */
    private static function botFramework(Input $given, array $headers, Stopped $clock): Verified
    {
        // Made, and its channel read, before the keys are read, which may refuse them before the
        // token is asked about.
        $bot = new BotFramework($given->text('app_id'), $given->maybe('cloud'));
        $channel = $given->text('channel');
        $keys = Jwks::read(Vector::json($given->any('jwks')));

        return Verified::ofToken($bot->verify($headers, $keys, $channel, $clock));
    }

    /**
     * The ID token an input presents, held to the rules it states by `openid`, as its own vectors
     * are: screened first with no key where the input says `screen`, and refused by the screen where
     * it would be. What it says is the delivery `Verified::ofToken` makes of it.
     */
    private static function idToken(Input $given, Stopped $clock): Verified
    {
        $rules = OpenIdVectorsTest::rules($given);
        $token = $given->text('token');
        // Read before the screen, which may refuse the token before any key is asked for.
        $jwks = Vector::json($given->any('jwks'));
        if ($given->any('screen') === true) {
            $rules->screen($token, $clock);
        }

        return Verified::ofToken($rules->check($token, $jwks, $clock));
    }
}
