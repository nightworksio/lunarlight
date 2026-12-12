<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Tests;

use DateTimeImmutable;
use Lunarlight\Backoff\Backoff;
use Lunarlight\Gateway\Discord;
use Lunarlight\Gateway\GatewayError;
use Lunarlight\Gateway\Limits;
use Lunarlight\Gateway\Slack;
use Lunarlight\Http\Response;
use Lunarlight\Http\Unanswered;
use Lunarlight\Secret\Secret;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;
use Random\Randomizer;
use RuntimeException;

/**
 * Every vector of `vectors/gateway/`, whose shapes are written at the head of
 * `crates/lunarlight-gateway/tests/vectors.rs`. Each case is one session, scripted, on the
 * platform its first directory names.
 *
 * The Slack sessions whose app-level token a header cannot carry as it is written are passed over:
 * the crate refuses them as `bad_token` when the session is made, and this package does not check
 * one. So is a wait Slack names to a part of a second that a float holds a millisecond short,
 * which only a reading exactly as it is written answers, and this package reads it through a
 * float. So is a request for a connection that goes unanswered as one no client sends,
 * `slack/unsendable-stops`, which the `http` package's `Unanswered` does not name.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'gateway';

    /** The cases passed over, by the start of their paths. */
    protected const array PASSED_OVER = [
        'slack/token-unwritable-',
        'slack/rate-limit-waits-to-the-millisecond-slack-names',
        'slack/unsendable-stops',
    ];

    /** What a step may name. */
    private const array STEPS = [
        'start', 'tick', 'stop', 'suspend', 'resumable', 'frame', 'closed', 'send', 'answer', 'acknowledge', 'link',
    ];

    protected function answer(Input $input): array
    {
        $settings = $input->object('settings');
        $random = new Randomizer(new Script(array_map(self::number(...), $input->list('draws'))));
        $steps = $input->objects('steps');

        return ['ok' => match ($this->kind()) {
            'discord' => self::discord($settings, $random, $steps),
            'slack' => self::slack($settings, $random, $steps),
            default => throw new RuntimeException("no platform {$this->kind()}"),
        }];
    }

    private static function number(mixed $value): int
    {
        return \is_int($value) ? $value : throw new RuntimeException('a draw is no number');
    }

    /**
     * @return array{Backoff, Limits} the backoff and the limits the settings name, each the default
     *                                where they name none
     */
    private static function common(Input $settings): array
    {
        $backoff = Backoff::standard();
        if ($settings->has('backoff')) {
            $waits = $settings->object('backoff');
            $backoff = new Backoff(
                $waits->number('first_ms'),
                $waits->number('longest_ms'),
                $waits->any('jitter') === true,
            );
        }
        $limits = new Limits();
        if ($settings->has('limits')) {
            $bounds = $settings->object('limits');
            $limits = new Limits()->bytes($bounds->number('bytes'))->depth($bounds->number('depth'));
        }

        return [$backoff, $limits];
    }

    /**
     * Each step's answer, or the kind of the error it threw, with when the session next wants the
     * time.
     *
     * @param list<Input> $steps
     * @param callable(): ?DateTimeImmutable $deadline
     * @param callable(Input, DateTimeImmutable): array<array-key, mixed> $each
     *
     * @return list<array<array-key, mixed>>
     */
    private static function stepped(array $steps, callable $deadline, callable $each): array
    {
        return array_map(static function (Input $step) use ($deadline, $each): array {
            $at = DateTimeImmutable::createFromTimestamp(0)->modify("+{$step->number('at_ms')} milliseconds");
            foreach (self::STEPS as $name) {
                $step->any($name);
            }
            try {
                $answered = $each($step, $at);
                $answered = array_is_list($answered) ? ['out' => $answered] : $answered;
            } catch (GatewayError $error) {
                $answered = ['error' => $error->kind()];
            }

            return [...$answered, 'deadline_ms' => self::millis($deadline())];
        }, $steps);
    }

    private static function millis(?DateTimeImmutable $at): ?int
    {
        return $at === null ? null : (int) $at->format('U') * 1000 + (int) $at->format('v');
    }

    /** @return array<string, mixed> what a session stopped for, as a vector writes it */
    private static function stopped(GatewayError $error): array
    {
        return ['stop' => array_filter(
            ['kind' => $error->kind(), 'code' => $error->closeCode, 'status' => $error->status, 'said' => $error->said],
            static fn(mixed $value): bool => $value !== null,
        )];
    }

    private static function json(string $text): mixed
    {
        return json_decode($text, flags: JSON_THROW_ON_ERROR);
    }

    /**
     * @param list<Input> $steps
     *
     * @return list<array<array-key, mixed>>
     */
    private static function discord(Input $settings, Randomizer $random, array $steps): array
    {
        [$backoff, $limits] = self::common($settings);
        $chosen = new Discord\Settings()->backoff($backoff)->limits($limits);
        if ($settings->has('hello_ms')) {
            $chosen = $chosen->helloWithin($settings->number('hello_ms'));
        }
        if ($settings->has('domains')) {
            $chosen = $chosen->domains($settings->texts('domains'));
        }
        if ($settings->has('gateway')) {
            $chosen = $chosen->gateway($settings->text('gateway'));
        }
        $identify = Discord\Identify::of($settings->has('intents') ? $settings->number('intents') : 0)->properties(
            $settings->maybe('os') ?? 'test',
            $settings->maybe('browser') ?? 'test',
            $settings->maybe('device') ?? 'test',
        );
        if ($settings->has('shard')) {
            [$id, $count] = array_map(self::number(...), $settings->list('shard'));
            $identify = $identify->shard($id, $count) ?? $identify;
        }
        $token = Secret::of($settings->maybe('token') ?? 'discord-bot-token');
        if ($settings->has('resume_from')) {
            $from = $settings->object('resume_from');
            $left = new Discord\Resumable(
                Secret::of($from->text('session_id')),
                $from->number('sequence'),
                $from->maybe('url'),
            );
            $session = Discord\Session::resumeFrom($token, $identify, $chosen, $random, $left);
        } else {
            $session = new Discord\Session($token, $identify, $chosen, $random);
        }

        return self::stepped(
            $steps,
            $session->deadline(...),
            static function (Input $step, DateTimeImmutable $at) use ($session): array {
                $effects = match (true) {
                    $step->any('resumable') === true => null,
                    $step->any('start') === true => $session->start($at),
                    $step->any('tick') === true => $session->tick($at),
                    $step->any('stop') === true => $session->stop(),
                    $step->any('suspend') === true => $session->suspend(),
                    $step->has('frame') => $session->received($at, $step->text('frame')),
                    $step->has('closed') => $session->closed(
                        $at,
                        $step->any('closed') === null ? null : $step->number('closed'),
                    ),
                    $step->has('send') => self::sent($session, $at, $step->object('send')),
                    default => throw new RuntimeException('a Discord step this runner does not know'),
                };
                if ($effects === null) {
                    $resumable = $session->resumable();

                    return ['resumable' => $resumable === null ? null : [
                        'session_id' => $resumable->sessionId()->expose(),
                        'sequence' => $resumable->sequence(),
                        'url' => $resumable->url(),
                    ]];
                }

                return array_map(static fn(Discord\Effect $effect): array => match ($effect->act) {
                    Discord\Act::Connect => ['connect' => $effect->url],
                    Discord\Act::Send => ['send' => self::json($effect->frame?->expose() ?? '')],
                    Discord\Act::Close => ['close' => $effect->code],
                    Discord\Act::Dispatch => ['dispatch' => [
                        'name' => $effect->dispatch?->name(),
                        'sequence' => $effect->dispatch?->sequence(),
                        'data' => self::json($effect->dispatch?->data() ?? ''),
                    ]],
                    Discord\Act::Stop => self::stopped(
                        $effect->error ?? throw new RuntimeException('a stop without its error'),
                    ),
                }, $effects);
            },
        );
    }

    /** @return list<Discord\Effect> */
    private static function sent(Discord\Session $session, DateTimeImmutable $at, Input $send): array
    {
        return $session->send(
            $at,
            $send->number('op'),
            json_encode($send->any('d'), JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE),
        );
    }

    /** What the request for a connection came to, as a step writes it. */
    private static function slackAnswer(Input $answer): Response|Unanswered
    {
        $unanswered = $answer->maybe('unanswered');
        if ($unanswered !== null) {
            return Unanswered::from($unanswered);
        }
        $headers = array_map(static function (mixed $pair): array {
            if (!\is_array($pair) || !\is_string($pair[0] ?? null) || !\is_string($pair[1] ?? null)) {
                throw new RuntimeException('a header is no pair of texts');
            }

            return [$pair[0], $pair[1]];
        }, $answer->list('headers'));

        return new Response($answer->number('status'), $headers, $answer->maybe('body') ?? '');
    }

    /**
     * @param list<Input> $steps
     *
     * @return list<array<array-key, mixed>>
     */
    private static function slack(Input $settings, Randomizer $random, array $steps): array
    {
        [$backoff, $limits] = self::common($settings);
        $chosen = new Slack\Settings()->backoff($backoff)->limits($limits);
        if ($settings->has('hello_ms')) {
            $chosen = $chosen->helloWithin($settings->number('hello_ms'));
        }
        if ($settings->has('domains')) {
            $chosen = $chosen->domains($settings->texts('domains'));
        }
        if ($settings->has('renew_before_ms')) {
            $chosen = $chosen->renewBefore($settings->number('renew_before_ms'));
        }
        if ($settings->has('api')) {
            $chosen = $chosen->api($settings->text('api'));
        }
        $session = new Slack\Session(Secret::of($settings->maybe('token') ?? 'slack-app-token'), $chosen, $random);
        $newest = 0;

        return self::stepped(
            $steps,
            $session->deadline(...),
            static function (Input $step, DateTimeImmutable $at) use ($session, &$newest): array {
                $link = $step->has('link') ? $step->number('link') : $newest;
                $effects = match (true) {
                    $step->any('start') === true => $session->start(),
                    $step->any('tick') === true => $session->tick($at),
                    $step->any('stop') === true => $session->stop(),
                    $step->has('frame') => $session->received($at, $link, $step->text('frame')),
                    $step->has('closed') => $session->closed($at, $link),
                    $step->has('answer') => $session->answered($at, self::slackAnswer($step->object('answer'))),
                    $step->has('acknowledge') => self::acknowledged($session, $step->object('acknowledge')),
                    default => throw new RuntimeException('a Slack step this runner does not know'),
                };
                foreach ($effects as $effect) {
                    if ($effect->act === Slack\Act::Connect && $effect->link !== null) {
                        $newest = $effect->link;
                    }
                }

                return array_map(static fn(Slack\Effect $effect): array => match ($effect->act) {
                    Slack\Act::Open => ['open' => [
                        'method' => $effect->request?->method,
                        'url' => $effect->request?->url->expose(),
                        'headers' => array_map(
                            static fn(array $header): array => [$header[0], $header[1]->expose()],
                            $effect->request->headers ?? [],
                        ),
                    ]],
                    Slack\Act::Connect => [
                        'connect' => ['link' => $effect->link, 'url' => $effect->address?->expose()],
                    ],
                    Slack\Act::Send => [
                        'send' => ['link' => $effect->link, 'frame' => self::json($effect->frame?->expose() ?? '')],
                    ],
                    Slack\Act::Close => ['close' => ['link' => $effect->link, 'code' => $effect->code]],
                    Slack\Act::Hello => ['hello' => ['connections' => $effect->connections]],
                    Slack\Act::Envelope => ['envelope' => [
                        'id' => $effect->envelope?->id(),
                        'kind' => $effect->envelope?->kind(),
                        'payload' => self::json($effect->envelope?->payload() ?? ''),
                        'accepts_response_payload' => $effect->envelope?->acceptsResponsePayload(),
                        'retry_attempt' => $effect->envelope?->retryAttempt(),
                        'retry_reason' => $effect->envelope?->retryReason(),
                    ]],
                    Slack\Act::Stop => self::stopped(
                        $effect->error ?? throw new RuntimeException('a stop without its error'),
                    ),
                }, $effects);
            },
        );
    }

    /** @return list<Slack\Effect> */
    private static function acknowledged(Slack\Session $session, Input $acknowledge): array
    {
        $payload = $acknowledge->any('payload');

        // A payload of `null` is none, as Rust reads an `Option` of JSON.
        return $session->acknowledge(
            $acknowledge->text('envelope_id'),
            $payload === null
                ? null
                : json_encode($payload, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE),
        );
    }
}
