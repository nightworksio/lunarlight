<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use Lunarlight\Mail;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Refusing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * No refusal of `Lunarlight\Mail\` shows a credential it was handed (AGENTS.md rule 3): neither
 * its message, nor its trace, nor the arguments of the extension's frames in it, as
 * {@see Refusing::showsNothing()} reads them. The credentials here are made up, and spelled in two
 * halves so that no scanner reads them as real ones.
 */
final class MailNoTraceShowsTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no refusal may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** @return array<string, array{Closure(): mixed}> */
    public static function refusals(): array
    {
        return [
            'a password its mechanism cannot carry' => [
                static fn(): mixed => Mail\Auth::plain('sender', Secret::of(self::SECRET . "\0")),
            ],
            'a password that is not UTF-8' => [
                static fn(): mixed => Mail\Auth::login('sender', Secret::of(self::SECRET . "\xFF")),
            ],
            "a provider's token its header cannot carry" => [
                static fn(): mixed => Mail\Vendors\Api::postmark(Secret::of(self::SECRET . "\r\n")),
            ],
            'a field the message writes, holding a token' => [
                static fn(): mixed => new Mail\Message(
                    Mail\Mailbox::parse('releases@example.org'),
                    new Mail\Recipients([Mail\Mailbox::parse('ops@example.org')]),
                    new Mail\MessageId('1a2b3c', 'example.org'),
                    new DateTimeImmutable(),
                )->field('Subject', self::SECRET),
            ],
            'a message holding a token that DATA cannot carry' => [
                static fn(): mixed => Mail\Mail::stuffed(self::SECRET . "\n"),
            ],
            'a server that sends no reply, repeating a token' => [
                static fn(): mixed => Mail\Dialogue::probing('client.example.org', Mail\Opening::Tls)
                    ->receive(self::SECRET . "\r\n"),
            ],
        ];
    }

    /** @param Closure(): mixed $refused */
    #[DataProvider('refusals')]
    public function testNoTraceShowsWhatItWasHanded(Closure $refused): void
    {
        Refusing::showsNothing($refused, self::SECRET, self::SHOWN);
    }
}
