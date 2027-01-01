<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use DateTimeImmutable;
use Lunarlight\Backoff\Backoff;
use Lunarlight\Gateway\Discord;
use Lunarlight\Gateway\GatewayError;
use Lunarlight\Gateway\Limits;
use Lunarlight\Gateway\Lost;
use Lunarlight\Gateway\LostKind;
use Lunarlight\Gateway\Slack;
use Lunarlight\Http\Headers;
use Lunarlight\Http\HttpError;
use Lunarlight\Http\Response;
use Lunarlight\Http\UnansweredKind;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Draws;
use Lunarlight\Tests\Support\Files;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\Millis;
use Lunarlight\Tests\Support\VectorsTestCase;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;
use Random\Randomizer;
use RuntimeException;

/**
 * Every vector of `vectors/gateway/discord/` and `vectors/gateway/slack/`, answered by the
 * extension's sessions as the crate's own runner answers it: each case one session, scripted, told
 * the time at each step, its waits spread by a randomizer that hands the draws the case names. The
 * shapes are written at the head of `crates/lunarlight-gateway/tests/vectors.rs`. A driven session,
 * `vectors/gateway/driven/`, is the crate's alone, as its `CRATE-ONLY.md` says. Every field of a case
 * is read before anything is made of them, as a refusal ends the case.
 *
 * @phpstan-type Step array{at: DateTimeImmutable, call: string, link: ?int, given: mixed}
 * @phpstan-type Settings array{
 *     token: ?string, gateway: ?string, api: ?string, agent: ?string, os: ?string, browser: ?string,
 *     device: ?string, hello_ms: ?int, renew_before_ms: ?int, lasts_at_most_ms: ?int, intents: ?int,
 *     caller_waits: bool,
 *     shard: array{int, int}|null, domains: list<string>|null, backoff: ?Backoff, limits: Limits,
 *     resume_from: array{string, int, ?string}|null,
 * }
 */
final class GatewayVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'gateway';

    /** How a value a step sends is written as the JSON text it is, as the crate's runner writes it. */
    private const int WRITTEN = JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE
        | JSON_PRESERVE_ZERO_FRACTION;

    /** The calls a step makes, by the key that names each. */
    private const array CALLS = [
        'start', 'tick', 'stop', 'suspend', 'resumable', 'standing', 'frame', 'closed', 'send', 'answer',
        'acknowledge',
    ];

    /** The platform of the vector being answered: the first directory of its case. */
    private string $platform = '';

    #[Override]
    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(string $path): void
    {
        $case = substr($path, \strlen(Files::repository('vectors/' . self::COMPONENT) . '/'));
        $this->platform = explode('/', $case)[0];
        parent::testTheVectorIsAnswered($path);
    }

    protected function answer(Input $input): array
    {
        $settings = self::settings($input->object('settings'));
        $draws = array_map(
            static fn(mixed $draw): int => \is_int($draw) ? $draw : throw new RuntimeException('a draw is a number'),
            $input->list('draws'),
        );
        $steps = array_map(self::step(...), $input->objects('steps'));
        $random = new Randomizer(new Draws($draws));
        try {
            return match ($this->platform) {
                'discord' => ['ok' => self::discord($settings, $random, $steps)],
                'slack' => ['ok' => self::slack($settings, $random, $steps)],
                default => throw new RuntimeException("no platform {$this->platform}"),
            };
        } catch (GatewayError $refused) {
            return ['error' => $refused->kind()];
        }
    }

    /**
     * Every setting a case may name, each read, and `null` where it names none.
     *
     * @return Settings
     */
    private static function settings(Input $settings): array
    {
        $number = static fn(string $name): ?int => $settings->has($name) ? $settings->number($name) : null;
        $shard = $settings->has('shard') ? array_map(self::whole(...), $settings->list('shard')) : null;
        $read = [
            'token' => $settings->maybe('token'), 'gateway' => $settings->maybe('gateway'),
            'api' => $settings->maybe('api'), 'agent' => $settings->maybe('agent'), 'os' => $settings->maybe('os'),
            'browser' => $settings->maybe('browser'), 'device' => $settings->maybe('device'),
            'hello_ms' => $number('hello_ms'), 'renew_before_ms' => $number('renew_before_ms'),
            'lasts_at_most_ms' => $number('lasts_at_most_ms'),
            'intents' => $number('intents'), 'caller_waits' => $settings->any('caller_waits') === true,
            'shard' => $shard === null ? null : [$shard[0] ?? 0, $shard[1] ?? 0],
            'domains' => $settings->has('domains') ? $settings->texts('domains') : null,
            'backoff' => null, 'limits' => new Limits(), 'resume_from' => null,
        ];
        if ($settings->has('backoff')) {
            $waits = $settings->object('backoff');
            [$first, $longest] = [$waits->number('first_ms'), $waits->number('longest_ms')];
            $read['backoff'] = new Backoff($first, $longest, $waits->any('jitter') === true);
        }
        if ($settings->has('limits')) {
            $bounds = $settings->object('limits');
            $read['limits'] = $read['limits']->bytes($bounds->number('bytes'))->depth($bounds->number('depth'));
        }
        if ($settings->has('resume_from')) {
            $left = $settings->object('resume_from');
            $read['resume_from'] = [$left->text('session_id'), $left->number('sequence'), $left->maybe('url')];
        }

        return $read;
    }

    private static function whole(mixed $number): int
    {
        return \is_int($number) ? $number : throw new RuntimeException('a shard is two whole numbers');
    }

    /**
     * A step of a case: when, which call it makes, the connection it names, and what it hands over.
     *
     * @return Step
     */
    private static function step(Input $step): array
    {
        $at = Millis::at($step->number('at_ms'));
        $link = $step->has('link') ? $step->number('link') : null;
        foreach (self::CALLS as $call) {
            if (!$step->has($call)) {
                continue;
            }
            $given = match ($call) {
                'frame' => $step->text('frame'),
                'closed' => self::code($step->any('closed')),
                'send' => self::sent($step->object('send')),
                'answer' => self::response($step->object('answer')),
                'acknowledge' => self::acknowledged($step->object('acknowledge')),
                default => $step->any($call),
            };

            return ['at' => $at, 'call' => $call, 'link' => $link, 'given' => $given];
        }
        throw new RuntimeException('a step this runner does not know');
    }

    /** The close code `closed` names: none where it is `null`, or `true` as a Slack case writes it. */
    private static function code(mixed $closed): ?int
    {
        return \is_int($closed) ? $closed : null;
    }

    /** @return array{int, string} the opcode and the data a step sends, its data as JSON's text */
    private static function sent(Input $sent): array
    {
        return [$sent->number('op'), json_encode($sent->any('d'), self::WRITTEN)];
    }

    /** What the request for a connection came to, as a step writes it. */
    private static function response(Input $answer): Response|HttpError
    {
        [$status, $headers, $body, $unanswered] = [
            $answer->any('status'), $answer->list('headers'), $answer->maybe('body'), $answer->maybe('unanswered'),
        ];
        if ($unanswered !== null) {
            return HttpError::of(UnansweredKind::from($unanswered), Slack\Session::API, 'scripted');
        }
        /** @var list<array{string, string}> $headers */
        return new Response(\is_int($status) ? $status : 0, Headers::received($headers), $body ?? '');
    }

    /** @return array{string, ?string} the envelope a step acknowledges, and the payload as JSON's text */
    private static function acknowledged(Input $acknowledged): array
    {
        [$id, $payload] = [$acknowledged->text('envelope_id'), $acknowledged->any('payload')];

        // A payload of `null` is none, as Rust reads an `Option` of JSON.
        return [$id, $payload === null ? null : json_encode($payload, self::WRITTEN)];
    }

    /** The JSON `text` is, as a vector writes it. */
    private static function decoded(?string $text): mixed
    {
        return json_decode($text ?? 'null', flags: JSON_THROW_ON_ERROR | JSON_BIGINT_AS_STRING);
    }

    /**
     * The Discord session `settings` make, each step's answer, and when it next wants the time.
     *
     * @param Settings $settings
     * @param list<Step> $steps
     * @return list<array<string, mixed>>
     */
    private static function discord(array $settings, Randomizer $random, array $steps): array
    {
        $session = self::discordMade($settings, $random);
        $answers = [];
        foreach ($steps as ['at' => $at, 'call' => $call, 'given' => $given]) {
            $answers[] = self::discordStep($session, $at, $call, $given)
                + ['deadline_ms' => Millis::of($session->deadline())];
        }

        return $answers;
    }

    /**
     * What the step `call` at `at`, handed `given`, answers of `session`.
     *
     * @return array<string, mixed>
     */
    private static function discordStep(
        Discord\Session $session,
        DateTimeImmutable $at,
        string $call,
        mixed $given,
    ): array {
        if ($call === 'resumable') {
            return ['resumable' => self::resumable($session->resumable())];
        }
        if ($call === 'standing') {
            return ['standing' => ['beat_ms' => $session->beatEvery(), 'taken_up' => $session->takenUp()]];
        }
        try {
            $effects = match ($call) {
                'start' => $session->start($at),
                'tick' => $session->tick($at),
                'stop' => $session->stop(),
                'suspend' => $session->suspend(),
                'frame' => $session->received($at, \is_string($given) ? $given : ''),
                'closed' => $session->closed($at, \is_int($given) ? $given : null),
                'send' => $session->send($at, ...self::pair($given)),
                default => throw new RuntimeException("a Discord step this runner does not know: {$call}"),
            };
        } catch (GatewayError $refused) {
            return ['error' => $refused->kind()];
        }

        return ['out' => array_map(self::discordEffect(...), $effects)];
    }

    /**
     * The opcode and the data `given` holds.
     *
     * @return array{int, string}
     */
    private static function pair(mixed $given): array
    {
        if (!\is_array($given) || !\is_int($given[0] ?? null) || !\is_string($given[1] ?? null)) {
            throw new RuntimeException('a send is an opcode and its data');
        }

        return [$given[0], $given[1]];
    }

    /** @param Settings $settings */
    private static function discordMade(array $settings, Randomizer $random): Discord\Session
    {
        $chosen = new Discord\Settings()->limits($settings['limits']);
        $chosen = $settings['backoff'] === null ? $chosen : $chosen->backoff($settings['backoff']);
        $chosen = $settings['hello_ms'] === null ? $chosen : $chosen->helloWithin($settings['hello_ms']);
        $chosen = $settings['domains'] === null ? $chosen : $chosen->domains($settings['domains']);
        $chosen = $settings['gateway'] === null ? $chosen : $chosen->gateway($settings['gateway']);
        $chosen = $settings['caller_waits'] ? $chosen->callerWaits() : $chosen;
        $identify = new Discord\Identify($settings['intents'] ?? 0)->properties(
            $settings['os'] ?? 'test',
            $settings['browser'] ?? 'test',
            $settings['device'] ?? 'test',
        );
        if ($settings['shard'] !== null) {
            $identify = $identify->shard(...$settings['shard']) ?? throw new RuntimeException('no such shard');
        }
        $token = Secret::of($settings['token'] ?? 'discord-bot-token');
        if ($settings['resume_from'] === null) {
            return new Discord\Session($token, $identify, $chosen, $random);
        }
        [$id, $sequence, $url] = $settings['resume_from'];
        $left = new Discord\Resumable(Secret::of($id), $sequence, $url);

        return Discord\Session::resumeFrom($token, $identify, $chosen, $left, $random);
    }

    /** @return array{session_id: string, sequence: int, url: ?string}|null */
    private static function resumable(?Discord\Resumable $resumable): ?array
    {
        return $resumable === null ? null : [
            'session_id' => $resumable->sessionId()->expose(),
            'sequence' => $resumable->sequence,
            'url' => $resumable->url,
        ];
    }

    /** @return array<string, mixed> */
    private static function discordEffect(Discord\Effect $effect): array
    {
        return match ($effect->act) {
            Discord\Act::Connect => ['connect' => $effect->url],
            Discord\Act::Send => ['send' => self::decoded($effect->frame()?->expose())],
            Discord\Act::Close => ['close' => $effect->code],
            Discord\Act::Dispatch => ['dispatch' => self::dispatched($effect->dispatch)],
            Discord\Act::Lost => ['lost' => self::lost($effect->lost, $effect->wait)],
            Discord\Act::Stop => self::stopped($effect->error),
        };
    }

    /** @return array<string, mixed> */
    private static function dispatched(?Discord\Dispatch $dispatch): array
    {
        $dispatch ??= throw new RuntimeException('a dispatch holds its event');

        return [
            'name' => $dispatch->name,
            'sequence' => $dispatch->sequence,
            'data' => self::decoded($dispatch->data()),
        ];
    }

    /**
     * A connection lost, and the wait before the next, as a vector writes it.
     *
     * @return array<string, mixed>
     */
    private static function lost(?Lost $lost, ?int $wait): array
    {
        $lost ??= throw new RuntimeException('a loss says why');
        $shown = ['cause' => $lost->kind->value, 'wait_ms' => $wait];

        return match ($lost->kind) {
            LostKind::Closed => $shown + ['code' => $lost->code],
            LostKind::Unaddressed => $shown + ['status' => $lost->status, 'said' => $lost->said],
            default => $lost->unanswered === null ? $shown : $shown + ['unanswered' => $lost->unanswered->kind()],
        };
    }

    /**
     * What a session stopped for, as a vector writes it.
     *
     * @return array<string, mixed>
     */
    private static function stopped(?GatewayError $error): array
    {
        $error ??= throw new RuntimeException('a stop says why');
        $told = ['code' => $error->closeCode, 'status' => $error->status, 'said' => $error->said];

        $told = array_filter($told, static fn(mixed $told): bool => $told !== null);

        return ['stop' => ['kind' => $error->kind(), ...$told]];
    }

    /**
     * The Slack session `settings` make, each step's answer, and when it next wants the time.
     *
     * @param Settings $settings
     * @param list<Step> $steps
     * @return list<array<string, mixed>>
     */
    private static function slack(array $settings, Randomizer $random, array $steps): array
    {
        $chosen = new Slack\Settings()->limits($settings['limits']);
        $chosen = $settings['backoff'] === null ? $chosen : $chosen->backoff($settings['backoff']);
        $chosen = $settings['hello_ms'] === null ? $chosen : $chosen->helloWithin($settings['hello_ms']);
        $chosen = $settings['domains'] === null ? $chosen : $chosen->domains($settings['domains']);
        $renew = $settings['renew_before_ms'];
        $chosen = $renew === null ? $chosen : $chosen->renewBefore($renew);
        $lasts = $settings['lasts_at_most_ms'];
        $chosen = $lasts === null ? $chosen : $chosen->lastsAtMost($lasts);
        $chosen = $settings['api'] === null ? $chosen : $chosen->api($settings['api']);
        $chosen = $settings['agent'] === null ? $chosen : $chosen->agent($settings['agent']);
        $session = new Slack\Session(Secret::of($settings['token'] ?? 'slack-app-token'), $chosen, $random);
        $newest = 0;
        $answers = [];
        foreach ($steps as ['at' => $at, 'call' => $call, 'link' => $link, 'given' => $given]) {
            $link ??= $newest;
            try {
                $effects = match ($call) {
                    'start' => $session->start(),
                    'tick' => $session->tick($at),
                    'stop' => $session->stop(),
                    'frame' => $session->received($at, $link, \is_string($given) ? $given : ''),
                    'closed' => $session->closed($at, $link, \is_int($given) ? $given : null),
                    'answer' => $session->answered($at, $given instanceof Response ? $given : self::unanswered($given)),
                    'acknowledge' => $session->acknowledge(...self::envelope($given)),
                    default => throw new RuntimeException("a Slack step this runner does not know: {$call}"),
                };
                foreach ($effects as $effect) {
                    $newest = $effect->act === Slack\Act::Connect ? (int) $effect->link : $newest;
                }
                $answered = ['out' => array_map(self::slackEffect(...), $effects)];
            } catch (GatewayError $refused) {
                $answered = ['error' => $refused->kind()];
            }
            $answers[] = $answered + ['deadline_ms' => Millis::of($session->deadline())];
        }

        return $answers;
    }

    private static function unanswered(mixed $given): HttpError
    {
        return $given instanceof HttpError ? $given : throw new RuntimeException('an answer is a response or an error');
    }

    /** @return array{string, ?string} */
    private static function envelope(mixed $given): array
    {
        if (!\is_array($given) || !\is_string($given[0] ?? null)) {
            throw new RuntimeException('an acknowledgement names its envelope');
        }

        return [$given[0], \is_string($given[1] ?? null) ? $given[1] : null];
    }

    /** @return array<string, mixed> */
    private static function slackEffect(Slack\Effect $effect): array
    {
        return match ($effect->act) {
            Slack\Act::Open => ['open' => self::opened($effect)],
            Slack\Act::Connect => ['connect' => ['link' => $effect->link, 'url' => $effect->address()?->expose()]],
            Slack\Act::Send => [
                'send' => ['link' => $effect->link, 'frame' => self::decoded($effect->frame()?->expose())],
            ],
            Slack\Act::Close => ['close' => ['link' => $effect->link, 'code' => $effect->code]],
            Slack\Act::Hello => ['hello' => ['connections' => $effect->connections]],
            Slack\Act::Envelope => ['envelope' => self::delivered($effect->envelope)],
            Slack\Act::Lost => ['lost' => self::lost($effect->lost, $effect->wait) + ['link' => $effect->link]],
            Slack\Act::Stop => self::stopped($effect->error),
        };
    }

    /** @return array<string, mixed> */
    private static function opened(Slack\Effect $effect): array
    {
        $request = $effect->request() ?? throw new RuntimeException('an opening holds its request');
        $headers = [];
        foreach ($request->headers()->pairs() as [$name, $value]) {
            $headers[] = [$name, $value->expose()];
        }

        return ['method' => $request->method->value, 'url' => $request->url()->expose(), 'headers' => $headers];
    }

    /** @return array<string, mixed> */
    private static function delivered(?Slack\Envelope $envelope): array
    {
        $envelope ??= throw new RuntimeException('a delivery holds its envelope');

        return [
            'id' => $envelope->id,
            'kind' => $envelope->kind,
            'payload' => self::decoded($envelope->payload()),
            'accepts_response_payload' => $envelope->acceptsResponsePayload,
            'retry_attempt' => $envelope->retryAttempt,
            'retry_reason' => $envelope->retryReason,
        ];
    }
}
