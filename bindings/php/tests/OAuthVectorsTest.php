<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Http\Headers;
use Lunarlight\Http\Method;
use Lunarlight\Http\Request;
use Lunarlight\Http\Response;
use Lunarlight\OAuth\Client;
use Lunarlight\OAuth\DeviceAuthorization;
use Lunarlight\OAuth\Encoding;
use Lunarlight\OAuth\Grant;
use Lunarlight\OAuth\OAuthError;
use Lunarlight\OAuth\Revocation;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Files;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\OAuthAuthorizationCases;
use Lunarlight\Tests\Support\OAuthKeyCases;
use Lunarlight\Tests\Support\OAuthRequestCases;
use Lunarlight\Tests\Support\OAuthResourceCases;
use Lunarlight\Tests\Support\OAuthVendorCases;
use Lunarlight\Tests\Support\Scripted;
use Lunarlight\Tests\Support\VectorsTestCase;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;
use RuntimeException;

/**
 * Every vector of `vectors/oauth/`, answered by the extension's classes as the crate's own runner
 * answers it: the requests a client writes and how their answers are read, a held token, a
 * provider's keys, an assertion, PKCE, a browser's authorization, discovery, a device, a
 * revocation, an API's checks of the tokens it is handed, its metadata and its challenge, and the
 * services under `Vendors\`. The shapes are written at the head of
 * `crates/lunarlight-oauth/tests/vectors.rs` and of its `vectors/guarding.rs`.
 *
 * Every field of a case is read before anything is made of them, as a refusal ends the case. Where
 * a provider or an issuer is asked, it is asked through a {@see Scripted} client: what a vector
 * does not script is refused by a throw, as a request nothing answered, and an answer that is
 * `null` is refused the same way, as one that timed out.
 *
 * The cases of each family are answered by a trait of its own in `Support/`, `OAuth<Family>Cases`,
 * and what the families share is here.
 *
 * @phpstan-type Setting (
 *     array{'order', list<string>}
 *     | array{'encoding', string}
 *     | array{'within', int}
 *     | array{'agent', string}
 * )
 */
final class OAuthVectorsTest extends VectorsTestCase
{
    use OAuthRequestCases;
    use OAuthKeyCases;
    use OAuthAuthorizationCases;
    use OAuthResourceCases;
    use OAuthVendorCases;

    protected const string COMPONENT = 'oauth';

    /** The cases the crate's runner names a refusal of by its kind alone. */
    private const array NAMED = ['refusal', 'held', 'assertion', 'pkce', 'callback'];

    /** The case being answered, below `vectors/oauth/` and without `.json`. */
    private string $case = '';

    #[Override]
    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(string $path): void
    {
        $case = substr($path, \strlen(Files::repository('vectors/' . self::COMPONENT) . '/'));
        $this->case = substr($case, 0, -\strlen('.json'));
        parent::testTheVectorIsAnswered($path);
    }

    protected function answer(Input $input): array
    {
        $parts = [...explode('/', $this->case), '', '', ''];
        $made = self::made($parts, $input);
        try {
            return ['ok' => $made()];
        } catch (OAuthError $refused) {
            return \in_array($parts[0], self::NAMED, true) ? ['error' => $refused->kind()] : self::refused($refused);
        }
    }

    /**
     * What the case whose directories are `parts` makes of `input`, read whole.
     *
     * @param list<string> $parts
     * @return Closure(): mixed
     */
    private static function made(array $parts, Input $input): Closure
    {
        [$kind, $part] = $parts;

        return match ($kind) {
            'request' => self::request(self::grant($input), $input),
            'preview' => self::preview(self::grant($input), $input),
            'token' => self::token(self::response($input)),
            'refusal' => self::refusal(self::response($input)),
            'held' => self::held($input),
            'keys' => self::keys($input),
            'assertion' => self::assertion($input),
            'pkce' => self::pkce($input),
            'authorization' => self::authorization($input),
            'callback' => self::cameBack($input),
            'discovery' => match ($part) {
                'url' => self::discoveryUrl($input),
                'kept' => self::discoveryKept($input),
                default => self::discoveryRead($input),
            },
            'device' => match ($part) {
                'read' => self::deviceRead($input),
                'poll' => self::poll($input),
                'request' => self::request(self::deviceAuthorization($input), $input),
                default => self::preview(self::deviceAuthorization($input), $input),
            },
            'revocation' => match ($part) {
                'read' => self::revoked(self::response($input)),
                'request' => self::request(self::revocation($input), $input),
                default => self::preview(self::revocation($input), $input),
            },
            'access' => self::access($input, $part === 'form' ? self::form($input->object('form')) : null),
            'introspection' => $part === 'request' ? self::introspectionRequest($input) : self::introspected($input),
            'resource' => $part === 'write' ? self::resourceWrite($input) : self::resourceRead($input),
            'challenge' => self::challenge($input),
            'vendors' => self::vendors(\array_slice($parts, 1), $input),
            default => throw new RuntimeException("no kind of case {$kind}"),
        };
    }

    /**
     * A refusal as a vector expects it: its kind, the most bytes read of an answer too long, the
     * member of the metadata it is about and what is wrong with a URL, each where it names one.
     *
     * @return array<string, mixed>
     */
    private static function refused(OAuthError $refused): array
    {
        return array_filter([
            'error' => $refused->kind(),
            'most_bytes' => $refused->mostBytes,
            'endpoint' => $refused->endpoint,
            'fault' => $refused->fault?->value,
        ], static fn(mixed $value): bool => $value !== null);
    }

    /**
     * What `made` answers, or what an answer that gave nothing names, as `device/read/` writes it.
     *
     * @param Closure(): array<string, mixed> $made
     * @return array<string, mixed>
     */
    private static function failing(Closure $made): array
    {
        try {
            return $made();
        } catch (OAuthError $error) {
            $most = $error->mostBytes === null ? [] : ['most_bytes' => $error->mostBytes];

            return ['failed' => [...self::named($error), ...$most]];
        }
    }

    /**
     * What a refusal names, as `refusal/` writes it, its wait in seconds.
     *
     * @return array<string, mixed>
     */
    private static function named(OAuthError $error): array
    {
        return [
            'kind' => $error->kind(),
            'status' => $error->status,
            'code' => $error->code,
            'number' => $error->number,
            'retry_after' => $error->retryAfter === null ? null : intdiv($error->retryAfter, 1000),
        ];
    }

    /** The answer `input` gives: its status, headers and body, the body `null` where it was dropped. */
    private static function response(Input $input): Response
    {
        $headers = Headers::received(array_map(self::pair(...), $input->list('headers')));

        return self::answeredWith($input->number('status'), $input->maybe('body'), $headers);
    }

    /** The answer of `status` with `body`, which is `null` where it was dropped for its length. */
    private static function answeredWith(int $status, ?string $body, ?Headers $headers = null): Response
    {
        $headers ??= Headers::received([]);

        return $body === null
            ? new Response($status, $headers, null, Request::MOST)
            : new Response($status, $headers, $body);
    }

    /** @return array{string, string} */
    private static function pair(mixed $pair): array
    {
        return \is_array($pair) && \is_string($pair[0] ?? null) && \is_string($pair[1] ?? null)
            ? [$pair[0], $pair[1]]
            : throw new RuntimeException('a pair is two texts');
    }

    /**
     * The parameters `input` lists, each `[what, value]` or `["with", name, value]`.
     *
     * @return list<array{string, string, string}>
     */
    private static function params(Input $input): array
    {
        return array_map(static function (mixed $param): array {
            \assert(\is_array($param) && \is_string($param[0]) && \is_string($param[1]));

            $with = $param[2] ?? '';

            return [$param[0], $param[1], \is_string($with) ? $with : throw new RuntimeException('a value is a text')];
        }, $input->list('params'));
    }

    /** The instant `text`, RFC 3339, as a clock that stands still at it. */
    private static function at(string $text): StoppedClock
    {
        return new StoppedClock(new DateTimeImmutable($text));
    }

    /**
     * The client the `client` of `input` names, and whether its secret is bound to hosts.
     *
     * @return array{Closure(): Client, bool}
     */
    private static function client(Input $input): array
    {
        $client = $input->object('client');
        [$proof, $id] = [$client->text('proof'), $client->maybe('id')];
        [$secret, $assertion] = [$client->maybe('secret'), $client->maybe('assertion')];
        $onlyTo = $client->has('only_to') ? $client->texts('only_to') : null;
        $made = static function () use ($proof, $id, $secret, $assertion, $onlyTo): Client {
            $bound = Secret::of((string) $secret);
            $bound = $onlyTo === null ? $bound : $bound->onlyTo($onlyTo);

            return match ($proof) {
                'public' => Client::public((string) $id),
                'unnamed' => Client::unnamed(),
                'basic' => Client::basic((string) $id, $bound),
                'post' => Client::post((string) $id, $bound),
                'assertion' => Client::assertion(Secret::of((string) $assertion), $id),
                default => throw new RuntimeException('no such proof'),
            };
        };

        return [$made, $onlyTo !== null];
    }

    /**
     * What sets a request: `allowing_http` where `input` asks, and every setting of `input`, and
     * of its `again` after them.
     *
     * @return array{bool, list<Setting>}
     */
    private static function set(Input $input): array
    {
        $again = $input->has('again') ? self::settings($input->object('again')) : [];

        return [self::allowingHttp($input), [...self::settings($input), ...$again]];
    }

    /**
     * `made`, set as `set` says, which `set` reads from a vector's input.
     *
     * @param array{bool, list<Setting>} $set
     *
     * @return ($made is Grant ? Grant : ($made is DeviceAuthorization ? DeviceAuthorization : Revocation))
     */
    private static function settled(
        Grant|DeviceAuthorization|Revocation $made,
        array $set,
    ): Grant|DeviceAuthorization|Revocation {
        [$allowing, $settings] = $set;
        $made = $allowing ? $made->allowingHttp() : $made;
        foreach ($settings as $setting) {
            $made = match ($setting[0]) {
                'order' => $made->order($setting[1]),
                'encoding' => $made->encoding(Encoding::from($setting[1])),
                'within' => $made->within($setting[1]),
                'agent' => $made->identified($setting[1]),
            };
        }

        return $made;
    }

    /**
     * The order, the encoding, the bound and the agent `input` gives, each where it gives one.
     *
     * @return list<Setting>
     */
    private static function settings(Input $input): array
    {
        $settings = [];
        if ($input->has('order')) {
            $settings[] = ['order', $input->texts('order')];
        }
        if ($input->has('encoding')) {
            $settings[] = ['encoding', $input->text('encoding')];
        }
        if ($input->has('within')) {
            $settings[] = ['within', $input->number('within')];
        }
        if ($input->has('agent')) {
            $settings[] = ['agent', $input->text('agent')];
        }

        return $settings;
    }

    /** Whether `input` allows plain `http` to any host. */
    private static function allowingHttp(Input $input): bool
    {
        return $input->any('allowing_http') === true;
    }

    /**
     * What `request` is, as a vector writes it: the most bytes of its answer read where `within`
     * narrows them, and why its secret may not be sent where it goes where the secret is `bound`.
     *
     * @return array<string, mixed>
     */
    private static function sent(Request $request, bool $within, bool $bound): array
    {
        $sent = [
            'method' => $request->method->value,
            'url' => $request->url()->expose(),
            'headers' => array_map(
                static fn(array $pair): array => [$pair[0], $pair[1]->expose()],
                $request->headers()->pairs(),
            ),
            'body' => $request->payload()->expose(),
        ];
        if ($within) {
            $sent['most'] = $request->most;
        }
        if ($bound) {
            $misdirected = $request->misdirected();
            $sent['misdirected'] = $misdirected === null
                ? null
                : ['kind' => $misdirected->kind(), 'host' => $misdirected->host];
        }

        return $sent;
    }

    /**
     * What a step's provider answers: once, `null` for nothing, or `false` where it is not asked.
     */
    private static function answering(Input $step): Response|false|null
    {
        if (!$step->has('answer')) {
            return false;
        }

        return $step->any('answer') === null ? null : self::response($step->object('answer'));
    }

    /** A service that gives `answer` once at `url`, as {@see self::answering()} reads it. */
    private static function service(Response|false|null $answer, Method $method, string $url): Scripted
    {
        return $answer === false ? Scripted::nothing() : Scripted::answering($method, $url, $answer);
    }
}
