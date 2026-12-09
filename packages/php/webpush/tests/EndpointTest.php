<?php

declare(strict_types=1);

namespace Lunarlight\WebPush\Tests;

use Lunarlight\Tools\Tables;
use Lunarlight\WebPush\Endpoint;
use Lunarlight\WebPush\Kind;
use Lunarlight\WebPush\WebPushError;
use PHPUnit\Framework\TestCase;

final class EndpointTest extends TestCase
{
    public function testTheBoundsAreTheCrates(): void
    {
        self::assertSame(Endpoint::MOST_BYTES, Tables::of('webpush')['MOST_ENDPOINT_BYTES'] ?? null);
    }

    public function testEveryPushServicesEndpointIsTakenAsItWasGiven(): void
    {
        foreach ([
            'https://fcm.googleapis.com/fcm/send/dpH5lCsTSSM:APA91bHqjZxM0VImWWqDRN7U0a3AycjUf4O-byuxb_wJsKRaKvV_iKw',
            'https://updates.push.services.mozilla.com/wpush/v2/gAAAAABk',
            'https://web.push.apple.com/QGuQyavXutnMkR-Hb8MEp9Wcp0UxRQRwXEUZXF6fsl0',
            'https://wns2-par02p.notify.windows.com/w/?token=BQYAAAB',
        ] as $text) {
            self::assertSame($text, Endpoint::of($text)->expose());
        }
    }

    public function testItsOriginAndHostAreWrittenOneWay(): void
    {
        $read = Endpoint::of('https://Push.Example.NET:443/push/abc');
        self::assertSame('https://push.example.net', $read->origin());
        self::assertSame('push.example.net', $read->host());
        $port = Endpoint::of('https://push.example.net:8443/push');
        self::assertSame('https://push.example.net:8443', $port->origin());
        self::assertSame('push.example.net', $port->host());
        $literal = Endpoint::of('https://[2001:db8::1]:8443/push');
        self::assertSame('https://[2001:db8::1]:8443', $literal->origin());
        self::assertSame('[2001:db8::1]', $literal->host());
        self::assertSame('[2001:db8::1]', Endpoint::of('https://[2001:db8::1]/push')->host());
    }

    public function testAnEndpointIsAnHttpsUrlWithAHostAndNoLoginOrFragment(): void
    {
        $longest = 'https://push.example.net/' . str_repeat('a', Endpoint::MOST_BYTES - 25);
        self::assertSame($longest, Endpoint::of($longest)->expose());
        foreach ([
            $longest . 'a',
            'http://push.example.net/push',
            'https://user:pass@push.example.net/push',
            'https://push.example.net/push#here',
            'https:///push',
            'push.example.net/push',
            '',
        ] as $text) {
            try {
                Endpoint::of($text);
                self::fail($text);
            } catch (WebPushError $error) {
                self::assertSame(Kind::Endpoint, $error->reason);
            }
        }
    }

    public function testItShowsItsOriginAndNotThePathThatNamesTheBrowser(): void
    {
        $read = Endpoint::of('https://push.example.net/push/s3cr3t');
        $shown = print_r($read, true);
        self::assertStringContainsString('https://push.example.net', $shown);
        self::assertStringNotContainsString('s3cr3t', $shown);
        self::assertSame('https://push.example.net[REDACTED]', $read->url()->redacted());
        self::assertSame('https://push.example.net/push/s3cr3t', $read->url()->expose());
        foreach ([
            'https://Push.Example.NET/push/s3cr3t' => '[REDACTED]',
            'https://push.example.net:443/push/s3cr3t' => 'https://push.example.net[REDACTED]',
        ] as $text => $redacted) {
            self::assertSame($text, Endpoint::of($text)->url()->expose());
            self::assertSame($redacted, Endpoint::of($text)->url()->redacted());
        }
    }
}
