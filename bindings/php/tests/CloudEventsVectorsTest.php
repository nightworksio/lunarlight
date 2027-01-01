<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\CloudEvents\CloudEventError;
use Lunarlight\CloudEvents\Data;
use Lunarlight\CloudEvents\DataKind;
use Lunarlight\CloudEvents\Event;
use Lunarlight\CloudEvents\Limits;
use Lunarlight\CloudEvents\Message;
use Lunarlight\CloudEvents\Received;
use Lunarlight\Http\Headers;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;
use RuntimeException;
use stdClass;

/**
 * Every vector under `vectors/cloudevents/`, answered by the extension's classes as the crate's own
 * runner answers it. A case's kind is its first two directories, and the shapes are written at the
 * head of `crates/lunarlight-cloudevents/tests/vectors.rs`.
 */
final class CloudEventsVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'cloudevents';

    protected function answer(Input $input): array
    {
        $case = (string) $this->dataName();
        try {
            return ['ok' => match (true) {
                str_starts_with($case, 'json/read/') => self::parts(
                    Event::fromJson(self::bytes($input, 'document'), self::limits($input)),
                ),
                str_starts_with($case, 'json/batch/') => array_map(
                    self::parts(...),
                    Event::batchFromJson(self::bytes($input, 'document'), self::limits($input)),
                ),
                str_starts_with($case, 'json/each/') => array_map(
                    static fn(Event|CloudEventError $read): array => $read instanceof Event
                        ? ['ok' => self::parts($read)]
                        : self::told($read),
                    Event::eachOfBatch(self::bytes($input, 'document'), self::limits($input)),
                ),
                str_starts_with($case, 'json/write/') => self::event($input->object('event'))->toJson(),
                str_starts_with($case, 'http/read/') => self::read($input),
                str_starts_with($case, 'http/write/') => self::written($input),
                default => throw new RuntimeException("no kind of case {$case}"),
            }];
        } catch (CloudEventError $refused) {
            return self::told($refused);
        }
    }

    /**
     * `refused` as a vector writes it.
     *
     * @return array<string, string|int>
     */
    private static function told(CloudEventError $refused): array
    {
        return array_filter(
            ['error' => $refused->kind(), 'attribute' => $refused->attribute, 'event' => $refused->event],
            static fn(string|int|null $said): bool => $said !== null,
        );
    }

    /** What the input holds under `name` as a text, or in base64 under the same name and `_base64`. */
    private static function bytes(Input $input, string $name): string
    {
        $encoded = $input->maybe("{$name}_base64");

        return $encoded === null ? $input->text($name) : self::decoded($encoded);
    }

    private static function decoded(string $encoded): string
    {
        $bytes = base64_decode($encoded, true);

        return $bytes === false ? throw new RuntimeException("{$encoded} is no base64") : $bytes;
    }

    /** The limits a vector sets, each the extension's own where it sets none. */
    private static function limits(Input $input): Limits
    {
        $limits = new Limits();
        if (!$input->has('limits')) {
            return $limits;
        }
        $set = $input->object('limits');
        $limits = $set->has('bytes') ? $limits->bytes($set->number('bytes')) : $limits;
        $limits = $set->has('depth') ? $limits->depth($set->number('depth')) : $limits;
        $limits = $set->has('extensions') ? $limits->extensions($set->number('extensions')) : $limits;

        return $set->has('events') ? $limits->events($set->number('events')) : $limits;
    }

    /** The event a vector writes as its parts. */
    private static function event(Input $parts): Event
    {
        $media = $parts->maybe('datacontenttype');
        $event = new Event($parts->text('id'), $parts->text('source'), $parts->text('type'));
        $event = $parts->has('data')
            ? self::carrying($event, $parts->object('data'), $media)
            : $event->withoutData($media);
        $schema = $parts->maybe('dataschema');
        $event = $schema === null ? $event : $event->withSchema($schema);
        $subject = $parts->maybe('subject');
        $event = $subject === null ? $event : $event->withSubject($subject);
        $time = $parts->maybe('time');
        $event = $time === null ? $event : $event->withTime($time);
        foreach ((array) $parts->any('extensions') as $name => $value) {
            if (!\is_bool($value) && !\is_int($value) && !\is_string($value)) {
                throw new RuntimeException("{$name} is no value of an extension");
            }
            $event = $event->withExtension((string) $name, $value);
        }

        return $event;
    }

    private static function carrying(Event $event, Input $data, ?string $media): Event
    {
        return match (true) {
            $data->has('json') => $event->withJson($data->text('json'), $media),
            $data->has('text') => $event->withText($data->text('text'), $media ?? 'application/json'),
            default => $event->withBytes(self::decoded($data->text('base64')), $media),
        };
    }

    /** `event` as a vector writes it. */
    private static function parts(Event $event): stdClass
    {
        $parts = new stdClass();
        $own = [
            'id' => $event->id,
            'source' => $event->source(),
            'type' => $event->type,
            'datacontenttype' => $event->contentType(),
            'dataschema' => $event->schema(),
            'subject' => $event->subject(),
            'time' => $event->time(),
        ];
        foreach ($own as $name => $value) {
            if ($value !== null) {
                $parts->{$name} = $value;
            }
        }
        $extensions = new stdClass();
        foreach ($event->extensions() as [$name, $value]) {
            $extensions->{$name} = $value;
        }
        if ($event->extensions() !== []) {
            $parts->extensions = $extensions;
        }
        $data = $event->data();
        if ($data !== null) {
            $parts->data = self::payload($data);
        }

        return $parts;
    }

    /** @return array<string, string|null> */
    private static function payload(Data $data): array
    {
        return $data->kind === DataKind::Bytes
            ? ['base64' => base64_encode($data->bytes())]
            : [$data->kind->value => $data->text()];
    }

    /** @return array<string, mixed> */
    private static function read(Input $input): array
    {
        $headers = array_map(
            static fn(mixed $pair): array => \is_array($pair) && \is_string($pair[0]) && \is_string($pair[1])
                ? [$pair[0], $pair[1]]
                : throw new RuntimeException('a header is a name and a text'),
            $input->list('headers'),
        );
        $body = self::bytes($input, 'body');
        $received = Received::read(Headers::received($headers), $body, self::limits($input));

        return ['mode' => $received->mode->value, 'events' => array_map(self::parts(...), $received->events())];
    }

    /** @return array<string, mixed> */
    private static function written(Input $input): array
    {
        $mode = $input->text('mode');
        $events = array_map(self::event(...), $input->objects('events'));
        $message = match (true) {
            $mode === 'batched' => Message::batched($events),
            $mode === 'binary' && \count($events) === 1 => Message::binary($events[0]),
            $mode === 'structured' && \count($events) === 1 => Message::structured($events[0]),
            default => throw new RuntimeException("no message {$mode} of these events"),
        };
        $headers = [];
        foreach ($message->headers()->pairs() as [$name, $value]) {
            $headers[] = [$name, $value->expose()];
        }
        $body = $message->body();

        return [
            'headers' => $headers,
            ...(preg_match('//u', $body) === 1 ? ['body' => $body] : ['body_base64' => base64_encode($body)]),
        ];
    }
}
