<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\CloudEvents\CloudEventError;
use Lunarlight\CloudEvents\DataKind;
use Lunarlight\CloudEvents\Event;
use Lunarlight\CloudEvents\Limits;
use Lunarlight\CloudEvents\Message;
use Lunarlight\CloudEvents\Mode;
use Lunarlight\CloudEvents\Reason;
use Lunarlight\CloudEvents\Received;
use Lunarlight\Http\Headers;
use Lunarlight\Http\Method;
use Lunarlight\Http\Request;
use Lunarlight\Tests\Support\Said;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionClassConstant;
use stdClass;
use TypeError;
use ValueError;

/**
 * The classes of `Lunarlight\CloudEvents\`, for what the vectors do not ask: the crate's constants
 * and kinds, an event changed one part at a time, the values an extension takes, the request a
 * message is sent as, and what is refused before the crate is asked.
 */
final class CloudEventsClassesTest extends TestCase
{
    public function testTheConstantsAreTheCrates(): void
    {
        $limits = new Limits();
        $tables = Tables::of('cloudevents');

        // Read as the extension registers them, and not as the stubs declare them.
        foreach (['BATCH_JSON', 'EVENT_JSON', 'HEADER_PREFIX'] as $constant) {
            self::assertSame($tables[$constant], new ReflectionClassConstant(Message::class, $constant)->getValue());
        }
        self::assertSame(
            $tables['SPEC_VERSION'],
            new ReflectionClassConstant(Event::class, 'SPEC_VERSION')->getValue(),
        );
        self::assertSame(
            $tables['LIMITS'],
            [
                'bytes' => $limits->mostBytes(),
                'depth' => $limits->mostDepth(),
                'events' => $limits->mostEvents(),
                'extensions' => $limits->mostExtensions(),
            ],
        );
        self::assertIsArray($tables['KINDS']);
        self::assertSame(array_column($tables['KINDS'], 0), array_column(Reason::cases(), 'value'));
        self::assertSame($tables['MODES'], array_column(Mode::cases(), 'value'));
    }

    public function testEachLimitIsSetAlone(): void
    {
        $limits = new Limits()->bytes(1)->depth(2)->extensions(3)->events(4);

        self::assertSame(
            [1, 2, 3, 4],
            [$limits->mostBytes(), $limits->mostDepth(), $limits->mostExtensions(), $limits->mostEvents()],
        );
    }

    /** @return array<string, array{Closure(): Limits}> */
    public static function belowZero(): array
    {
        return [
            'the bytes' => [static fn(): Limits => new Limits()->bytes(-1)],
            'the depth' => [static fn(): Limits => new Limits()->depth(-1)],
            'the extensions' => [static fn(): Limits => new Limits()->extensions(-1)],
            'the events' => [static fn(): Limits => new Limits()->events(-1)],
        ];
    }

    /** @param Closure(): Limits $set */
    #[DataProvider('belowZero')]
    public function testALimitBelowZeroIsAValueError(Closure $set): void
    {
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage('a limit is a count from 0, not -1');
        $set();
    }

    public function testAnEventGoesOverHttpAndIsReadAsItWas(): void
    {
        $event = new Event('7f3a', '/orders', 'com.example.order.placed')
            ->withTime('2026-12-26T09:30:00Z')
            ->withExtension('tenant', 'acme')
            ->withJson('{"total":1250}');
        $message = Message::binary($event);
        $received = Received::read($message->headers(), $message->body());
        self::assertSame(Mode::Binary, $received->mode);
        self::assertSame('{"total":1250}', $received->events()[0]->data()?->text());
        self::assertSame($event->toJson(), $received->events()[0]->withoutData()->withJson('{"total":1250}')->toJson());
    }

    public function testAnEventIsChangedIntoAnother(): void
    {
        $event = new Event('1', '/s', 't');
        $changed = $event
            ->withSubject('x')
            ->withTime('2018-04-05T17:31:00Z')
            ->withSchema('https://example.com/s')
            ->withText('words', 'text/plain');

        self::assertSame(
            [null, null, null, null, null],
            [$event->subject(), $event->time(), $event->schema(), $event->contentType(), $event->data()],
        );
        self::assertSame(
            ['1', '/s', 't', 'x', '2018-04-05T17:31:00Z', 'https://example.com/s', 'text/plain'],
            [
                $changed->id,
                $changed->source(),
                $changed->type,
                $changed->subject(),
                $changed->time(),
                $changed->schema(),
                $changed->contentType(),
            ],
        );
        $data = $changed->data();
        self::assertSame(
            [DataKind::Text, 5, 'words', 'words'],
            [$data?->kind, $data?->length, $data?->text(), $data?->bytes()],
        );
        self::assertSame(['id' => '1', 'type' => 't'], get_object_vars($changed));
        self::assertNull($changed->withoutData()->contentType());
    }

    public function testBytesAreHandedOverAsTheyAre(): void
    {
        $data = new Event('1', '/s', 't')->withBytes("\xff\x00")->data();

        self::assertSame(
            [DataKind::Bytes, 2, null, "\xff\x00"],
            [$data?->kind, $data?->length, $data?->text(), $data?->bytes()],
        );
    }

    public function testAnExtensionIsABooleanAnIntegerOrAText(): void
    {
        $event = new Event('1', '/s', 't')
            ->withExtension('c', 'text')
            ->withExtension('b', -5)
            ->withExtension('a', false)
            ->withExtension('7', true);

        self::assertSame([['7', true], ['a', false], ['b', -5], ['c', 'text']], $event->extensions());
        self::assertSame(
            [false, -5, 'text', null],
            [$event->extension('a'), $event->extension('b'), $event->extension('c'), $event->extension('d')],
        );
    }

    public function testAnIntegerPast32BitsIsAValueError(): void
    {
        $event = new Event('1', '/s', 't');
        self::assertSame(2_147_483_647, $event->withExtension('a', 2_147_483_647)->extension('a'));

        $this->expectException(ValueError::class);
        $this->expectExceptionMessage('an integer of an extension is one of 32 bits');
        $event->withExtension('a', 2_147_483_648);
    }

    /** @return array<string, array{Closure(): mixed, string}> */
    public static function ofAnotherType(): array
    {
        $value = 'an extension is a bool, an int or a text of UTF-8';
        $events = 'a list of events was expected';

        return [
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            'a float' => [static fn(): Event => new Event('1', '/s', 't')->withExtension('a', 1.5), $value],
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            'null' => [static fn(): Event => new Event('1', '/s', 't')->withExtension('a', null), $value],
            'bytes that are no UTF-8' => [
                static fn(): Event => new Event('1', '/s', 't')->withExtension('a', "\xff"),
                $value,
            ],
            'a subject that is no UTF-8' => [
                static fn(): Event => new Event('1', '/s', 't')->withSubject("\xff"),
                'Invalid value given for argument',
            ],
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            'a batch of what is no event' => [static fn(): string => Event::batchToJson([new stdClass()]), $events],
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            'a message of what is no event' => [static fn(): Message => Message::batched(['1']), $events],
        ];
    }

    /** @param Closure(): mixed $given */
    #[DataProvider('ofAnotherType')]
    public function testAValueOfAnotherTypeIsATypeError(Closure $given, string $message): void
    {
        $this->expectException(TypeError::class);
        $this->expectExceptionMessage($message);
        $given();
    }

    public function testAnApplicationsOwnJsonIsHeldToADepthAndToNoLength(): void
    {
        $event = new Event('1', '/s', 't');
        $limits = new Limits();
        $long = '"' . str_repeat('a', $limits->mostBytes()) . '"';
        self::assertSame(strlen($long), $event->withJson($long)->data()?->length);

        $deep = str_repeat('[', $limits->mostDepth() + 1) . str_repeat(']', $limits->mostDepth() + 1);
        self::assertSame(
            Reason::TooDeep,
            self::refused(static fn(): mixed => $event->withJson($deep))->reason,
        );
    }

    public function testDataOfAnEventFormatIsNotSentInTheBinaryMode(): void
    {
        $event = new Event('1', '/s', 't')->withJson('{}', Message::EVENT_JSON);
        $refused = self::refused(static fn(): mixed => Message::binary($event));

        self::assertSame([Reason::Mode, 'datacontenttype'], [$refused->reason, $refused->attribute]);
        self::assertContains('cloudevents.kind.mode', Said::ids($refused->said()));
    }

    public function testABatchIsWrittenAndReadInItsOrder(): void
    {
        $events = [new Event('1', '/s', 't'), new Event('2', '/s', 't')];
        $batch = Event::batchToJson($events);

        self::assertSame($batch, Message::batched($events)->body());
        self::assertSame(['1', '2'], array_column(Event::batchFromJson($batch), 'id'));
    }

    public function testAnEventThatIsNoneCostsNoOtherOfItsBatch(): void
    {
        $read = Event::eachOfBatch('[1,{"specversion":"1.0","id":"2","source":"/s","type":"t"}]');

        self::assertCount(2, $read);
        [$refused, $event] = $read;
        self::assertInstanceOf(CloudEventError::class, $refused);
        self::assertSame([Reason::NotAnEvent, 0], [$refused->reason, $refused->event]);
        self::assertSame('event 0: the document is no JSON object', $refused->getMessage());
        self::assertInstanceOf(Event::class, $event);
        self::assertSame('2', $event->id);
        $none = self::refused(static fn(): mixed => Event::eachOfBatch('{}'));
        self::assertSame(Reason::NotABatch, $none->reason);
    }

    public function testARefusalNamesItsAttributeAndItsEvent(): void
    {
        $refused = self::refused(static fn(): mixed => Event::batchFromJson(
            '[{"specversion":"1.0","id":"1","source":"/s","type":"t"},{}]',
        ));

        self::assertSame(
            [Reason::Missing, 'specversion', 1, 'missing', Reason::Missing],
            [$refused->reason, $refused->attribute, $refused->event, $refused->kind(), $refused->reason()],
        );
        self::assertSame('event 1: specversion: a required attribute is missing', $refused->getMessage());

        $unread = self::refused(static fn(): mixed => Event::fromJson('{'));
        self::assertSame([Reason::Json, null, null], [$unread->reason, $unread->attribute, $unread->event]);
    }

    public function testAMessageIsPutOntoARequest(): void
    {
        $request = new Request(Method::Post, 'https://example.com/')
            ->header('Content-Type', 'text/plain')
            ->header('Accept', '*/*');
        $sent = Message::structured(new Event('1', '/s', 't'))->onto($request);

        self::assertSame(Message::EVENT_JSON, $sent->headers()->get('content-type')?->expose());
        self::assertCount(1, $sent->headers()->all('content-type'));
        self::assertSame('*/*', $sent->headers()->get('accept')?->expose());
        self::assertCount(2, $request->headers());
    }

    public function testTheTraceOfAnEventIsInItsExtensions(): void
    {
        $traceparent = '00-0af7651916cd43dd8448eb211c80319c-b9c7c989f97918e1-01';
        $event = new Event('1', '/s', 't')->withExtension('traceparent', $traceparent);
        $headers = Message::binary($event)->headers();

        self::assertSame($traceparent, $headers->get('ce-traceparent')?->expose());
        self::assertSame($traceparent, Received::read($headers, '')->events()[0]->extension('traceparent'));
    }

    public function testAHeaderThatIsNoEventsIsPassedOver(): void
    {
        $headers = Message::binary(new Event('1', '/s', 't'))->headers()->with('Authorization', 'Bearer x');

        self::assertSame([], Received::read($headers, '')->events()[0]->extensions());
        self::assertSame(
            Reason::Repeated,
            self::refused(static fn(): mixed => Received::read($headers->with('CE-ID', '2'), ''))->reason,
        );
        self::assertSame(
            Reason::TooLarge,
            self::refused(static fn(): mixed => Received::read($headers, '', new Limits()->bytes(1)))->reason,
        );
        self::assertSame(
            Reason::Missing,
            self::refused(static fn(): mixed => Received::read(new Headers(), ''))->reason,
        );
    }

    /** @param Closure(): mixed $made */
    private static function refused(Closure $made): CloudEventError
    {
        try {
            $made();
        } catch (CloudEventError $refused) {
            return $refused;
        }
        self::fail('it is refused');
    }
}
