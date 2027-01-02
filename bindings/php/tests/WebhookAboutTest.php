<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use DateTimeImmutable;
use Lunarlight\Tests\Support\Stopped;
use Lunarlight\Webhook\Reason;
use Lunarlight\Webhook\Refused;
use Lunarlight\Webhook\Scheme;
use Lunarlight\Webhook\Vendor;
use Lunarlight\Webhook\Verifier;
use PHPUnit\Framework\TestCase;

/** What a refusal is about: the header it names, and nothing where its reason names none. */
final class WebhookAboutTest extends TestCase
{
    public function testARefusalNamesTheHeaderItIsAbout(): void
    {
        $clock = new Stopped(new DateTimeImmutable('2027-01-15T08:00:00Z'));
        $verifier = new Verifier(Scheme::vendor(Vendor::GitHub), 'key');
        $name = 'x-hub-signature-256';
        $wrong = 'sha256=' . str_repeat('0', 64);
        foreach ([
            [[], Reason::Missing, $name],
            [[$name => [$wrong, $wrong]], Reason::Repeated, $name],
            [[$name => 'sha256=none'], Reason::Malformed, $name],
            [[$name => $wrong], Reason::WrongSignature, null],
        ] as [$headers, $reason, $what]) {
            try {
                $verifier->verify($headers, 'a', null, $clock);
                self::fail("a delivery was taken that is {$reason->name}");
            } catch (Refused $refused) {
                self::assertSame([$reason, $what], [$refused->reason, $refused->what]);
            }
        }
    }
}
