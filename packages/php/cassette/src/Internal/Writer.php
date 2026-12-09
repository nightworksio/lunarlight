<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Internal;

use JsonException;
use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\Pcre;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Cassette\Answered;
use Lunarlight\Cassette\Body;
use Lunarlight\Cassette\Cassette;
use Lunarlight\Cassette\Exchange;
use Lunarlight\Cassette\Limits;
use Lunarlight\Cassette\ReadError;
use SensitiveParameter;

/**
 * Writing a cassette, byte for byte as every implementation writes it: two spaces deep, `/` and
 * every character as itself, and a newline at the end.
 *
 * @internal
 */
final class Writer
{
    /**
     * `cassette` as its file holds it.
     *
     * @throws ReadError where what it holds is nothing a reader takes, such as a URL that is not
     *                   absolute: no file is written that cannot be read
     */
    public static function write(Cassette $cassette): string
    {
        $file = ['version' => Cassette::VERSION];
        if ($cassette->recordedAt !== null) {
            $file['recorded_at'] = Reader::written($cassette->recordedAt);
        }
        $file['exchanges'] = array_map(self::exchange(...), $cassette->exchanges);
        try {
            $json = json_encode($file, Json::WRITTEN | JSON_PRETTY_PRINT | JSON_THROW_ON_ERROR);
        } catch (JsonException) {
            // A text that is no UTF-8 has no JSON.
            throw ReadError::notJson();
        }
        // PHP indents by four spaces, and no string holds a line break of its own: each run of
        // spaces a line opens with is an indent, and half as long is two spaces a level.
        $json = Pcre::replacedBy(
            '/^ ++/m',
            static fn(#[SensitiveParameter] array $indent): string => str_repeat(' ', \strlen($indent[0]) >> 1),
            $json,
        ) . "\n";
        // No file is written that a reader with its default limits cannot read.
        Reader::read($json, new Limits());

        return $json;
    }

    /**
     * `text` in the pieces it is written in, so that a diff shows what changed.
     *
     * JSON is told by its first character and not by parsing it: the pieces mean nothing to a
     * reader, and every writer must cut in the same places.
     *
     * @return list<string>
     */
    public static function pieces(#[SensitiveParameter] string $text): array
    {
        $json = str_starts_with($text, '{') || str_starts_with($text, '[');
        $quoted = $escaped = false;
        $found = [];
        $from = 0;
        $length = \strlen($text);
        for ($at = 0; $at < $length; ++$at) {
            $character = $text[$at];
            $next = $text[$at + 1] ?? '';
            $opens = $json && !$quoted && str_contains('{[,', $character)
                && $next !== '' && !str_contains("\r\n}]", $next);
            if ($opens || $character === "\n") {
                $found[] = substr($text, $from, $at + 1 - $from);
                $from = $at + 1;
            }
            $quoted = $quoted !== ($character === '"' && !$escaped);
            $escaped = $quoted && $character === '\\' && !$escaped;
        }
        if ($from < $length) {
            $found[] = substr($text, $from);
        }

        return $found;
    }

    /** @return array<string, mixed> an exchange, its fields in the order the file has them */
    private static function exchange(Exchange $exchange): array
    {
        $request = $exchange->request;
        $written = ['request' => [
            'method' => $request->method,
            'url' => $request->url(),
            'headers' => self::lines($request->headers()),
            'body' => self::form($request->body()),
        ]];
        $answer = $exchange->answer;
        if ($answer instanceof Answered) {
            $written['response'] = [
                'status' => $answer->status,
                'headers' => self::lines($answer->headers()),
                'body' => self::form($answer->body()),
            ];
        } else {
            $written['failure'] = $answer->value;
        }
        if ($exchange->latencyMs !== null) {
            $written['latency_ms'] = $exchange->latencyMs;
        }

        return $written;
    }

    /**
     * Each header as the file writes it, in one line.
     *
     * @param list<array{string, string}> $headers
     *
     * @return list<string>
     */
    private static function lines(#[SensitiveParameter] array $headers): array
    {
        return Lists::map(
            static fn(#[SensitiveParameter] array $header): string => "{$header[0]}: {$header[1]}",
            $headers,
        );
    }

    /**
     * A body in the form the file writes it in: text where it is UTF-8, and Base64 where not.
     *
     * @return array<string, mixed>
     */
    private static function form(Body $body): array
    {
        $bytes = $body->bytes();
        if ($bytes === null) {
            \assert($body->omitted !== null, 'a body that is not in the cassette says why');

            return ['omitted' => $body->omitted->value];
        }
        $form = Utf8::is($bytes) ? ['text' => self::pieces($bytes)] : ['base64' => base64_encode($bytes)];

        return $body->scrubbed ? [...$form, 'scrubbed' => true] : $form;
    }
}
