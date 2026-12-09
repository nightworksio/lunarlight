<?php

declare(strict_types=1);

namespace Lunarlight\WebPush\Tests;

use DateTimeImmutable;
use LogicException;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Crypto\Base64Url;
use Lunarlight\Crypto\Compact;
use Lunarlight\Crypto\Curve;
use Lunarlight\Crypto\Subject;
use Lunarlight\Crypto\Subscription as Keys;
use Lunarlight\Crypto\Vapid;
use Lunarlight\Crypto\VapidKey;
use Lunarlight\CryptoRustCrypto\Push;
use Lunarlight\Http\Response;
use Lunarlight\Secret\Secret;
use Lunarlight\Tools\Drawn;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\Vector;
use Lunarlight\Tools\VectorsTestCase;
use Lunarlight\WebPush\Answer;
use Lunarlight\WebPush\Endpoint;
use Lunarlight\WebPush\Message;
use Lunarlight\WebPush\Sender;
use Lunarlight\WebPush\Subscription;
use Lunarlight\WebPush\Topic;
use Lunarlight\WebPush\Urgency;
use Lunarlight\WebPush\WebPushError;
use Override;
use RuntimeException;

/**
 * Each vector of `vectors/webpush/`, answered as the Rust crate's `tests/vectors.rs` describes it.
 * An ECDSA signature is random, so a token's is checked by the key's public half and not compared,
 * and a token whose signature does not hold is answered as one whose header is `unverified`.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'webpush';

    public function testEveryKindOfCaseIsAnswered(): void
    {
        $cases = array_keys(self::vectors());
        foreach (['endpoint/', 'topic/', 'subscription/', 'request/', 'answer/'] as $part) {
            self::assertNotEmpty(
                array_filter($cases, static fn(string $case): bool => str_starts_with($case, $part)),
                $part,
            );
        }
    }

    #[Override]
    protected function answer(Input $input): array
    {
        try {
            return ['ok' => match ($this->kind()) {
                'endpoint' => self::endpoint($input),
                'topic' => Topic::of($input->text('topic'))->text,
                'subscription' => self::subscription($input),
                'request' => self::request($input),
                'answer' => self::answered($input),
                default => throw new LogicException("no case of {$this->kind()} is answered here"),
            }];
        } catch (WebPushError $error) {
            return ['error' => $error->kind];
        }
    }

    /** @return array{origin: string, host: string} */
    private static function endpoint(Input $input): array
    {
        $read = Endpoint::of($input->text('endpoint'));

        return ['origin' => $read->origin(), 'host' => $read->host()];
    }

    private static function read(Input $input): Subscription
    {
        if ($input->has('json')) {
            return Subscription::fromJson($input->text('json'));
        }
        [$endpoint, $p256dh, $auth] = [$input->text('endpoint'), $input->text('p256dh'), $input->text('auth')];

        return Subscription::fromBase64Url($endpoint, $p256dh, Secret::named('auth', $auth));
    }

    /** @return array{endpoint: string, p256dh: string} */
    private static function subscription(Input $input): array
    {
        $read = self::read($input);

        return ['endpoint' => $read->endpoint->expose(), 'p256dh' => $read->keys->public->base64url()];
    }

    /** @return array<string, mixed> */
    private static function request(Input $input): array
    {
        // Every field is read before any is made into a value, so one refused first leaves none unread.
        $written = $input->object('key');
        $key = VapidKey::fromBase64Url($written->text('public'), Secret::named('vapid', $written->text('private')));
        $contact = Subject::of($input->text('subject'));
        $now = new DateTimeImmutable($input->text('now'));
        $lifetime = $input->has('lifetime') ? $input->number('lifetime') : Vapid::LIFETIME;
        $to = $input->object('subscription');
        [$endpoint, $p256dh, $auth] = [$to->text('endpoint'), $to->text('p256dh'), $to->text('auth')];
        $asked = $input->object('message');
        $payload = $asked->has('payload') ? base64_decode($asked->text('payload'), true) : null;
        $ttl = $asked->number('ttl');
        $urgency = $asked->has('urgency') ? Urgency::from($asked->text('urgency')) : null;
        $topic = $asked->has('topic') ? $asked->text('topic') : null;
        $padding = $asked->has('padding') ? $asked->number('padding') : 0;
        $drawn = (string) hex2bin($input->text('drawn'));

        $sender = new Sender(
            new StoppedClock($now),
            $key,
            $contact,
            $lifetime,
            seal: static fn(Keys $keys, string $plain, int $pad): string => Push::sealedPush(
                $keys,
                $plain,
                $pad,
                Drawn::of($drawn),
            ),
        );
        $subscription = Subscription::fromBase64Url($endpoint, $p256dh, Secret::of($auth));
        $message = \is_string($payload) ? Message::of($payload, $ttl) : Message::wake($ttl);
        $message = $urgency === null ? $message : $message->withUrgency($urgency);
        $message = $topic === null ? $message : $message->withTopic(Topic::of($topic));
        $request = $sender->request($subscription, $message->padded($padding));

        $token = null;
        $headers = [];
        foreach ($request->headers as [$name, $value]) {
            $shown = $value->expose();
            if ($name === 'Authorization' && preg_match('/\Avapid t=([^,]+), k=(.+)\z/', $shown, $parts) === 1) {
                $token = self::token($parts[1], $key);
                $shown = "vapid t=<token>, k={$parts[2]}";
            }
            $headers[] = [$name, $shown];
        }

        return [
            'method' => $request->method,
            'url' => $request->url->expose(),
            'headers' => $headers,
            'token' => $token,
            'body' => base64_encode($request->exposedBody() ?? ''),
        ];
    }

    /**
     * The texts `token` signs, where its signature holds by `key`'s public half.
     *
     * @return array{header: string, claims: string}
     */
    private static function token(string $token, VapidKey $key): array
    {
        $read = Compact::read($token);
        $der = Curve::P256->signatureToDer($read->signature()) ?? '';
        $holds = openssl_verify($read->signingInput(), $der, $key->public()->toPem(), 'sha256') === 1;
        [$header] = explode('.', $read->signingInput());

        return [
            'header' => $holds ? Base64Url::decoded($header) ?? '' : 'unverified',
            'claims' => $read->payload(),
        ];
    }

    /** @return array{answer: string, retry_after_ms: ?int} */
    private static function answered(Input $input): array
    {
        $headers = array_map(
            static fn(mixed $pair): array => \is_array($pair)
                && \is_string($pair[0] ?? null)
                && \is_string($pair[1] ?? null)
                    ? [$pair[0], $pair[1]]
                    : throw new RuntimeException('a header is a name and a value'),
            $input->list('headers'),
        );
        $read = Answer::read(new Response($input->number('status'), $headers, ''));

        return [
            'answer' => $read->name(),
            'retry_after_ms' => $read->retryAfter === null ? null : (int) round($read->retryAfter * 1000),
        ];
    }

    /** A case of a kind this package does not answer is refused, so a new kind is not answered as another. */
    public function testACaseOfAnotherKindIsRefused(): void
    {
        $this->expectException(LogicException::class);
        $this->answer(Vector::read(array_values(self::vectors())[0][0])->input);
    }
}
