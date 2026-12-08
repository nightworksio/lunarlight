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
use Lunarlight\Tools\Files;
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

    public function testEveryKindSaysWhatTheRustCrateSays(): void
    {
        $source = Files::read(Files::repository(self::CRATE . 'error.rs'));
        $start = strpos($source, 'impl fmt::Display for Kind');
        $end = strpos($source, 'pub enum Stage');
        self::assertIsInt($start);
        self::assertIsInt($end);
        $display = substr($source, $start, $end - $start);
        // Each arm, by its variant's name, and the text up to the next arm; the last arm, `_`,
        // is the one of `Unasked`.
        preg_match_all(
            '/(?:Self::(\w+)|(_)) =>(.*?)(?=(?:Self::\w+|_|dialogue) =>|\z)/s',
            $display,
            $arms,
            PREG_SET_ORDER,
        );
        $bounds = [
            'MOST_LOCAL' => Address::MOST_LOCAL,
            'MOST_LABEL' => Address::MOST_LABEL,
            'MOST_ADDRESS' => Address::MOST_ADDRESS,
            'MOST_NAME' => Mailbox::MOST_NAME,
            'MOST_RECIPIENTS' => Recipients::MOST,
            'MOST_FILENAME' => Attachment::MOST_FILENAME,
            'MOST_MEDIA_TYPE' => Attachment::MOST_MEDIA_TYPE,
            'MOST_ATTACHMENTS' => Attachment::MOST,
            'MOST_MESSAGE_ID' => MessageId::MOST,
        ];
        $said = [];
        foreach ($arms as $arm) {
            $name = $arm[2] === '_' ? 'Unasked' : $arm[1];
            preg_match_all('/"((?:[^"\\\\]|\\\\.)*)"/s', $arm[3], $literals);
            // A backslash at a line's end joins it to the next line's text without its indent,
            // `{{` and `}}` are braces, and `{NAME}` is the constant of that name.
            $text = (string) preg_replace('/\\\\\n\s*/', '', implode('', $literals[1]));
            $text = strtr($text, ['{{' => '{', '}}' => '}']);
            $said[$name] = (string) preg_replace_callback(
                '/\{([A-Z_]+)\}/',
                static fn(array $bound): string => (string) $bounds[$bound[1]],
                $text,
            );
        }
        foreach (Kind::cases() as $kind) {
            self::assertSame($said[$kind->name] ?? null, $kind->sentence(), $kind->name);
        }
        self::assertCount(\count(Kind::cases()), $said);
    }
}
