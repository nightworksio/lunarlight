<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use DateTimeImmutable;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Crypto\Compact;
use Lunarlight\Crypto\Subject;
use Lunarlight\Crypto\VapidKey;
use Lunarlight\Crypto\Verifier;
use Lunarlight\Http\Headers;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Decoded;
use Lunarlight\Tests\Support\Handed;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\Vector;
use Lunarlight\Tests\Support\VectorsTestCase;
use Lunarlight\WebPush\Answer;
use Lunarlight\WebPush\Endpoint;
use Lunarlight\WebPush\Message;
use Lunarlight\WebPush\Sender;
use Lunarlight\WebPush\Subscription;
use Lunarlight\WebPush\Topic;
use Lunarlight\WebPush\Urgency;
use Lunarlight\WebPush\WebPushError;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;
use Random\Randomizer;
use RuntimeException;

/**
 * Every vector of `vectors/webpush/`, answered by the extension's classes as the crate's own runner
 * answers it: which endpoints, subscriptions and topics are taken, the whole request a message is
 * pushed with, and how each push service's answer is read. The shapes are written at the head of
 * `crates/lunarlight-webpush/tests/vectors.rs`. An ECDSA signature is random, so a token's is
 * checked by the key's public half and not compared, and a token whose signature does not hold is
 * answered as one whose header is `unverified`.
 */
final class WebPushVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'webpush';

    /** The kind of the vector being answered: the first directory of its case. */
    private string $kind = '';

    #[Override]
    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(string $path): void
    {
        $this->kind = Vector::kindOf(self::COMPONENT, $path);
        parent::testTheVectorIsAnswered($path);
    }

    protected function answer(Input $input): array
    {
        try {
            return ['ok' => match ($this->kind) {
                'endpoint' => self::endpoint($input),
                'topic' => Topic::of($input->text('topic'))->text,
                'subscription' => self::subscription($input),
                'request' => self::request($input),
                'answer' => self::answered($input),
                default => throw new RuntimeException("no kind of case {$this->kind}"),
            }];
        } catch (WebPushError $refused) {
            return ['error' => $refused->kind()];
        }
    }

    /** @return array{origin: string, host: string, service: ?string} */
    private static function endpoint(Input $input): array
    {
        $endpoint = Endpoint::of($input->text('endpoint'));

        return [
            'origin' => $endpoint->origin,
            'host' => $endpoint->host,
            'service' => $endpoint->service?->value,
        ];
    }

    /** The subscription of a browser's JSON, or of its three values. */
    private static function read(Input $input): Subscription
    {
        if ($input->has('json')) {
            return Subscription::fromJson($input->text('json'));
        }

        return Subscription::fromBase64url(
            $input->text('endpoint'),
            $input->text('p256dh'),
            new Secret($input->text('auth'), 'auth'),
        );
    }

    /** @return array{endpoint: string, p256dh: string} */
    private static function subscription(Input $input): array
    {
        // Read first, as what is no subscription ends the case.
        $known = $input->any('known') === true;
        $read = self::read($input);
        $read = $known ? $read->known() : $read;

        return ['endpoint' => $read->endpoint()->expose(), 'p256dh' => $read->keys()->public->base64url()];
    }

    /**
     * @return array<string, mixed> the request a message is pushed with, its token's texts beside
     *                              it. Every field is read before anything is made of them, as a
     *                              refusal ends the case.
     */
    private static function request(Input $input): array
    {
        $key = $input->object('key');
        [$public, $private] = [$key->text('public'), $key->text('private')];
        [$subject, $now, $drawn] = [$input->text('subject'), $input->text('now'), $input->text('drawn')];
        $lifetime = $input->has('lifetime') ? $input->number('lifetime') : null;
        $asked = $input->object('message');
        $payload = $asked->maybe('payload');
        [$ttl, $urgency, $topic] = [$asked->number('ttl'), $asked->maybe('urgency'), $asked->maybe('topic')];
        $padding = $asked->has('padding') ? $asked->number('padding') : null;
        $subscription = $input->object('subscription');
        [$json, $endpoint] = [$subscription->maybe('json'), $subscription->maybe('endpoint')];
        [$p256dh, $auth] = [$subscription->maybe('p256dh'), $subscription->maybe('auth')];

        $key = VapidKey::fromBase64url($public, new Secret($private, 'vapid'));
        $sender = new Sender($key, Subject::of($subject));
        $sender = $lifetime === null ? $sender : $sender->lasting($lifetime);
        $to = $json === null
            ? Subscription::fromBase64url((string) $endpoint, (string) $p256dh, new Secret((string) $auth, 'auth'))
            : Subscription::fromJson($json);
        $message = $payload === null ? Message::wake($ttl) : Message::of(Decoded::base64($payload), $ttl);
        $message = $urgency === null ? $message : $message->withUrgency(Urgency::from($urgency));
        $message = $topic === null ? $message : $message->withTopic(Topic::of($topic));
        $message = $padding === null ? $message : $message->padded($padding);
        $random = new Randomizer(new Handed(Decoded::hex($drawn)));
        $clock = new StoppedClock(new DateTimeImmutable($now));

        return self::written($sender->request($to, $message, $random, $clock), $key);
    }

    /** @return array<string, mixed> `request` as a vector writes it, the token in its header as `<token>` */
    private static function written(Request $request, VapidKey $key): array
    {
        $token = null;
        $headers = [];
        foreach ($request->headers()->pairs() as [$name, $value]) {
            $value = $value->expose();
            if ($name === 'Authorization' && preg_match('/\Avapid t=(.+), k=(.+)\z/', $value, $carried) === 1) {
                $token = self::token($carried[1], $key);
                $value = "vapid t=<token>, k={$carried[2]}";
            }
            $headers[] = [$name, $value];
        }

        return [
            'method' => $request->method->value,
            'url' => $request->url()->expose(),
            'headers' => $headers,
            'token' => $token,
            'body' => base64_encode($request->payload()->expose()),
        ];
    }

    /** @return array{header: string, claims: string} the texts `token` signs, where its signature holds by `key` */
    private static function token(string $token, VapidKey $key): array
    {
        $read = Compact::read($token);
        $holds = Verifier::verify(
            Algorithm::EcdsaP256Sha256,
            $key->public(),
            $read->signingInput(),
            $read->signature(),
        );
        $header = explode('.', $read->signingInput())[0];

        return [
            'header' => $holds ? Decoded::base64url($header) : 'unverified',
            'claims' => $read->payload(),
        ];
    }

    /** @return array{answer: string, retry_after_ms: ?int} */
    private static function answered(Input $input): array
    {
        /** @var list<array{string, string}> $pairs the pairs a vector writes */
        $pairs = $input->list('headers');
        $headers = Headers::received($pairs);
        $answer = Answer::read(new Response($input->number('status'), $headers));

        return ['answer' => $answer->kind->value, 'retry_after_ms' => $answer->retryAfter];
    }
}
