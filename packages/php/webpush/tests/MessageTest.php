<?php

declare(strict_types=1);

namespace Lunarlight\WebPush\Tests;

use Exception;
use Lunarlight\Tools\Tables;
use Lunarlight\WebPush\Kind;
use Lunarlight\WebPush\Message;
use Lunarlight\WebPush\Topic;
use Lunarlight\WebPush\Urgency;
use Lunarlight\WebPush\WebPushError;
use PHPUnit\Framework\TestCase;

final class MessageTest extends TestCase
{
    public function testTheBoundsAreTheCrates(): void
    {
        $rust = Tables::of('webpush');
        self::assertSame(Message::MOST_TTL, $rust['MOST_TTL'] ?? null);
        self::assertSame(Topic::MOST_CHARS, $rust['MOST_TOPIC_CHARS'] ?? null);
    }

    public function testEachUrgencyIsWrittenAsRfc8030NamesIt(): void
    {
        self::assertSame(
            ['very-low', 'low', 'normal', 'high'],
            array_map(static fn(Urgency $urgency): string => $urgency->name(), Urgency::cases()),
        );
    }

    public function testATopicIsUpTo32CharactersOfBase64url(): void
    {
        foreach (['a', 'Az09-_', str_repeat('x', Topic::MOST_CHARS)] as $text) {
            self::assertSame($text, Topic::of($text)->text);
        }
        foreach (['', str_repeat('x', Topic::MOST_CHARS + 1), 'a b', 'a+b', 'a/b', 'a=', 'é', "a\n"] as $text) {
            try {
                Topic::of($text);
                self::fail($text);
            } catch (WebPushError $error) {
                self::assertSame(Kind::Topic, $error->reason);
            }
        }
    }

    public function testAMessageIsOfNormalUrgencyUnderNoTopicAndNotPadded(): void
    {
        $message = Message::of('hello', 60);
        self::assertSame('hello', $message->payload());
        self::assertSame(60, $message->ttl);
        self::assertSame(Urgency::Normal, $message->urgency);
        self::assertNull($message->topic);
        self::assertSame(0, $message->padding);
        $asked = $message->withUrgency(Urgency::High)->withTopic(Topic::of('news'))->padded(7);
        self::assertSame(
            ['hello', 60, Urgency::High, 'news', 7],
            [$asked->payload(), $asked->ttl, $asked->urgency, $asked->topic?->text, $asked->padding],
        );
        $topic = $message->padded(3)->withTopic(Topic::of('t'))->withUrgency(Urgency::Low);
        self::assertSame([3, 't', Urgency::Low], [$topic->padding, $topic->topic?->text, $topic->urgency]);
    }

    public function testAWakeHasNoPayload(): void
    {
        $wake = Message::wake(30);
        self::assertNull($wake->payload());
        self::assertSame(30, $wake->ttl);
    }

    public function testItShowsItsPayloadByItsLength(): void
    {
        $shown = print_r(Message::of('s3cr3t', 60)->withTopic(Topic::of('news')), true);
        self::assertStringNotContainsString('s3cr3t', $shown);
        self::assertStringContainsString('[payload] => 6', $shown);
        self::assertStringContainsString('[topic] => news', $shown);
        self::assertStringContainsString('[urgency] => normal', $shown);
        self::assertStringContainsString('[payload] => ' . PHP_EOL, print_r(Message::wake(1), true));
    }

    public function testNoDumpNorItsJsonShowsThePayload(): void
    {
        $message = Message::of('s3cr3t', 60)->withTopic(Topic::of('news'));
        $dumps = [var_export($message, true), print_r((array) $message, true), (string) json_encode($message)];
        foreach ($dumps as $shown) {
            self::assertStringNotContainsString('s3cr3t', $shown);
        }
        self::assertSame(
            '{"payload":6,"ttl":60,"urgency":"normal","topic":"news","padding":0}',
            json_encode($message),
        );
        self::assertSame(
            '{"payload":null,"ttl":1,"urgency":"normal","topic":null,"padding":0}',
            json_encode(Message::wake(1)),
        );
        $this->expectException(Exception::class);
        serialize($message);
    }
}
