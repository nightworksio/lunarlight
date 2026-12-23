<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use Lunarlight\Http\Authorization;
use Lunarlight\Http\Credential;
use Lunarlight\Http\Method;
use Lunarlight\Http\Request;
use Lunarlight\Secret\Bound;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use RuntimeException;

/**
 * What the classes of `Lunarlight\Http\` answer the vectors of `vectors/http/bound/`: a request
 * that carries secrets bound to hosts, held to them at its own URL and at the URL a redirect leads
 * to, as the crate's own runner answers them.
 */
final class HttpBound
{
    /** How a case of these is named. */
    public const string KIND = 'bound/';

    /**
     * Which bound secret the request of the case may not take to its URL, or to the input's `to`
     * where it has one, how it is refused where no client sends it, and whether any printing of
     * the request or of either refusal shows the value.
     *
     * @return array<string, mixed>
     */
    public static function answer(Input $input): array
    {
        $value = $input->text('value');
        $request = self::request($input->text('url'), $value, $input->objects('carried'));
        $to = $input->maybe('to');
        $refused = $to === null ? $request->misdirected() : $request->misdirectedTo($to);
        $unsendable = $request->unsendable();
        $shown = $request->shown() . $request->shown(true) . (string) $refused . ($unsendable?->getMessage() ?? '');
        foreach (array_filter([$request, $refused, $unsendable, ...$request->carries()]) as $held) {
            $shown .= implode('', Printing::printed($held));
        }

        return [
            'refused' => $refused === null
                ? null
                : ['kind' => $refused->kind(), 'secret' => $refused->secret, 'host' => $refused->host],
            'unsendable' => $unsendable?->kind(),
            'printed' => str_contains($shown, $value),
        ];
    }

    /**
     * The request of a case: its URL with each secret held `in` its `query` after it, then each
     * secret in a header in the order given, and a body sealed from the secrets held in it.
     *
     * @param list<Input> $carried
     */
    private static function request(string $url, string $value, array $carried): Request
    {
        $held = array_map(
            static fn(Input $one): array => [$one->text('in'), self::secret($one, $value)],
            $carried,
        );
        $request = new Request(Method::Get, self::each(SecretText::of($url), $held, 'query', '?key='));
        foreach ($held as [$place, $secret]) {
            $request = match ($place) {
                'bearer' => $request->bearer(Credential::of($secret)),
                'header' => $request->header('X-Api-Key', $secret),
                'basic' => $request->header(
                    'Authorization',
                    Authorization::basicHeader('user', $secret)
                        ?? throw new RuntimeException('the value is no password of basic credentials'),
                ),
                'query', 'body' => $request,
                default => throw new RuntimeException("{$place} is no place a vector's secret is held in"),
            };
        }
        $body = self::each(SecretText::empty(), $held, 'body', 'key=');

        return $body->holdsSecret() ? $request->sealedFrom($body) : $request;
    }

    /**
     * `text` with each secret of `held` that is held in `place` after it, the first after `first`
     * and each other after `&key=`.
     *
     * @param list<array{string, Secret}> $held
     */
    private static function each(SecretText $text, array $held, string $place, string $first): SecretText
    {
        $before = $first;
        foreach ($held as [$in, $secret]) {
            if ($in === $place) {
                $text = $text->and($before)->andSecret($secret);
                $before = '&key=';
            }
        }

        return $text;
    }

    /**
     * The secret of the value `value` that `held` describes: its name, its hosts and whether they
     * take plain `http`.
     */
    private static function secret(Input $held, string $value): Secret
    {
        $secret = new Secret($value, $held->maybe('name'));
        $plain = $held->any('plain') === true;
        if ($held->any('hosts') === null) {
            return $secret;
        }
        $bound = Bound::of($held->texts('hosts'));

        return $secret->boundTo($plain ? $bound->overPlain() : $bound);
    }
}
