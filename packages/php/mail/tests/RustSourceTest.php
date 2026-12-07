<?php

declare(strict_types=1);

namespace Lunarlight\Mail\Tests;

use Lunarlight\Mail\Address;
use Lunarlight\Mail\Attachment;
use Lunarlight\Mail\Dialogue;
use Lunarlight\Mail\Internal\Characters;
use Lunarlight\Mail\Internal\Head;
use Lunarlight\Mail\Mail;
use Lunarlight\Mail\Mailbox;
use Lunarlight\Mail\Message;
use Lunarlight\Mail\MessageId;
use Lunarlight\Mail\Recipients;
use Lunarlight\Mail\Replies;
use Lunarlight\Tools\RustConstants;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/** Every bound and every word is the Rust crate's, so the two cannot drift. */
final class RustSourceTest extends TestCase
{
    private const string CRATE = 'crates/lunarlight-mail/src/';

    /** @return iterable<string, array{string, string, list<string|int>}> */
    public static function constants(): iterable
    {
        yield 'MOST_LOCAL' => ['address.rs', 'MOST_LOCAL', [Address::MOST_LOCAL]];
        yield 'MOST_LABEL' => ['address.rs', 'MOST_LABEL', [Address::MOST_LABEL]];
        yield 'MOST_ADDRESS' => ['address.rs', 'MOST_ADDRESS', [Address::MOST_ADDRESS]];
        yield 'MOST_NAME' => ['address.rs', 'MOST_NAME', [Mailbox::MOST_NAME]];
        yield 'ATEXT' => ['address.rs', 'ATEXT', [Characters::ATEXT]];
        yield 'MOST_FILENAME' => ['attachment.rs', 'MOST_FILENAME', [Attachment::MOST_FILENAME]];
        yield 'MOST_MEDIA_TYPE' => ['attachment.rs', 'MOST_MEDIA_TYPE', [Attachment::MOST_MEDIA_TYPE]];
        yield 'MOST_ATTACHMENTS' => ['attachment.rs', 'MOST_ATTACHMENTS', [Attachment::MOST]];
        yield 'MOST_BASE64_LINE' => ['attachment.rs', 'MOST_BASE64_LINE', [Attachment::MOST_BASE64_LINE]];
        yield 'MIXED_BOUNDARY' => ['attachment.rs', 'MIXED_BOUNDARY', [Attachment::MIXED_BOUNDARY]];
        yield 'RELATED_BOUNDARY' => ['attachment.rs', 'RELATED_BOUNDARY', [Attachment::RELATED_BOUNDARY]];
        yield 'MOST_QUOTED_LINE' => ['body.rs', 'MOST_QUOTED_LINE', [Mail::MOST_QUOTED_LINE]];
        yield 'MOST_LINE' => ['dialogue.rs', 'MOST_LINE', [Mail::MOST_LINE]];
        yield 'QUIT' => ['dialogue.rs', 'QUIT', [Dialogue::QUIT]];
        yield 'MOST_HEADER_LINE' => ['header.rs', 'MOST_HEADER_LINE', [Head::MOST_HEADER_LINE]];
        yield 'MOST_ENCODED_LINE' => ['header.rs', 'MOST_ENCODED_LINE', [Head::MOST_ENCODED_LINE]];
        yield 'MOST_ENCODED_WORD' => ['header.rs', 'MOST_ENCODED_WORD', [Head::MOST_ENCODED_WORD]];
        yield 'MOST_FIELD_NAME' => ['header.rs', 'MOST_FIELD_NAME', [Head::MOST_FIELD_NAME]];
        yield 'MOST_RECIPIENTS' => ['message.rs', 'MOST_RECIPIENTS', [Recipients::MOST]];
        yield 'BOUNDARY' => ['message.rs', 'BOUNDARY', [Message::BOUNDARY]];
        yield 'MOST_MESSAGE_ID' => ['message.rs', 'MOST_MESSAGE_ID', [MessageId::MOST]];
        yield 'MOST_REPLY_LINES' => ['reply.rs', 'MOST_REPLY_LINES', [Replies::MOST_LINES]];
    }

    /** @param list<string|int> $php */
    #[DataProvider('constants')]
    public function testTheConstantIsTheRustCrates(string $file, string $name, array $php): void
    {
        self::assertSame(RustConstants::in(self::CRATE . $file, $name), $php);
    }
}
