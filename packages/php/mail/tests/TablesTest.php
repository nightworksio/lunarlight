<?php

declare(strict_types=1);

namespace Lunarlight\Mail\Tests;

use Lunarlight\Mail\Address;
use Lunarlight\Mail\Attachment;
use Lunarlight\Mail\Dialogue;
use Lunarlight\Mail\Internal\Characters;
use Lunarlight\Mail\Internal\Head;
use Lunarlight\Mail\Kind;
use Lunarlight\Mail\Mail;
use Lunarlight\Mail\Mailbox;
use Lunarlight\Mail\Message;
use Lunarlight\Mail\MessageId;
use Lunarlight\Mail\Recipients;
use Lunarlight\Mail\Replies;
use Lunarlight\Tools\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/** Every bound and every word is the Rust crate's table, so the two cannot drift. */
final class TablesTest extends TestCase
{
    /** @return iterable<string, array{string, mixed}> */
    public static function constants(): iterable
    {
        yield 'MOST_LOCAL' => ['MOST_LOCAL', Address::MOST_LOCAL];
        yield 'MOST_LABEL' => ['MOST_LABEL', Address::MOST_LABEL];
        yield 'MOST_ADDRESS' => ['MOST_ADDRESS', Address::MOST_ADDRESS];
        yield 'MOST_NAME' => ['MOST_NAME', Mailbox::MOST_NAME];
        yield 'ATEXT' => ['ATEXT', Characters::ATEXT];
        yield 'MOST_FILENAME' => ['MOST_FILENAME', Attachment::MOST_FILENAME];
        yield 'MOST_MEDIA_TYPE' => ['MOST_MEDIA_TYPE', Attachment::MOST_MEDIA_TYPE];
        yield 'MOST_ATTACHMENTS' => ['MOST_ATTACHMENTS', Attachment::MOST];
        yield 'MOST_BASE64_LINE' => ['MOST_BASE64_LINE', Attachment::MOST_BASE64_LINE];
        yield 'MIXED_BOUNDARY' => ['MIXED_BOUNDARY', Attachment::MIXED_BOUNDARY];
        yield 'RELATED_BOUNDARY' => ['RELATED_BOUNDARY', Attachment::RELATED_BOUNDARY];
        yield 'MOST_QUOTED_LINE' => ['MOST_QUOTED_LINE', Mail::MOST_QUOTED_LINE];
        yield 'MOST_LINE' => ['MOST_LINE', Mail::MOST_LINE];
        yield 'QUIT' => ['QUIT', Dialogue::QUIT];
        yield 'MOST_HEADER_LINE' => ['MOST_HEADER_LINE', Head::MOST_HEADER_LINE];
        yield 'MOST_ENCODED_LINE' => ['MOST_ENCODED_LINE', Head::MOST_ENCODED_LINE];
        yield 'MOST_ENCODED_WORD' => ['MOST_ENCODED_WORD', Head::MOST_ENCODED_WORD];
        yield 'MOST_FIELD_NAME' => ['MOST_FIELD_NAME', Head::MOST_FIELD_NAME];
        yield 'MOST_RECIPIENTS' => ['MOST_RECIPIENTS', Recipients::MOST];
        yield 'BOUNDARY' => ['BOUNDARY', Message::BOUNDARY];
        yield 'MOST_MESSAGE_ID' => ['MOST_MESSAGE_ID', MessageId::MOST];
        yield 'MOST_REPLY_LINES' => ['MOST_REPLY_LINES', Replies::MOST_LINES];
    }

    #[DataProvider('constants')]
    public function testTheConstantIsTheRustCrates(string $name, mixed $php): void
    {
        self::assertSame(Tables::of('mail')[$name] ?? null, $php);
    }

    public function testEveryKindSaysWhatTheRustCrateSays(): void
    {
        $said = Tables::of('mail')['KINDS'] ?? null;
        self::assertIsArray($said);
        foreach (Kind::cases() as $kind) {
            self::assertSame($said[$kind->value] ?? null, $kind->sentence(), $kind->name);
        }
        self::assertCount(\count(Kind::cases()), $said);
    }
}
