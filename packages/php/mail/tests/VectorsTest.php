<?php

declare(strict_types=1);

namespace Lunarlight\Mail\Tests;

use DateTimeImmutable;
use Lunarlight\Mail\Address;
use Lunarlight\Mail\Attachment;
use Lunarlight\Mail\Auth;
use Lunarlight\Mail\Dialogue;
use Lunarlight\Mail\Envelope;
use Lunarlight\Mail\Mail;
use Lunarlight\Mail\Mailbox;
use Lunarlight\Mail\MailError;
use Lunarlight\Mail\Message;
use Lunarlight\Mail\MessageId;
use Lunarlight\Mail\Next;
use Lunarlight\Mail\Opening;
use Lunarlight\Mail\Recipients;
use Lunarlight\Mail\Replies;
use Lunarlight\Secret\Secret;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\Vector;
use Lunarlight\Tools\VectorsTestCase;
use RuntimeException;

/**
 * Every vector of `vectors/mail/`, whose shapes are written at the head of
 * `crates/lunarlight-mail/tests/vectors.rs`. A case's kind is told by its first directory, and an
 * error is its kind.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'mail';

    /**
     * Every vector but those of `vendors/`, a provider's HTTP request and its answer, which the
     * crate's `vendors` feature and the TypeScript twin answer: a PHP application sends through
     * a provider's own SDK, and this package holds the message and the SMTP dialogue alone.
     *
     * @return array<string, array{string}>
     */
    public static function vectors(): array
    {
        return array_filter(
            Vector::paths(self::COMPONENT),
            static fn(string $case): bool => !str_starts_with($case, 'vendors/'),
            ARRAY_FILTER_USE_KEY,
        );
    }

    protected function answer(Input $input): array
    {
        try {
            return ['ok' => match ($this->kind()) {
                'address' => self::address($input),
                'mailbox' => self::mailbox($input),
                'message-id' => ['id' => (string) MessageId::parse($input->text('text'))],
                'header' => self::header($input),
                'body' => ['encoded' => Mail::quotedPrintable($input->text('text'))],
                'date' => ['date' => Mail::date(new DateTimeImmutable($input->text('time')))],
                'message' => self::message($input),
                'attachment' => self::part(self::attachment($input)),
                'stuffing' => ['data' => Mail::stuffed($input->text('message'))],
                'reply' => self::reply($input),
                'dialogue' => self::dialogue($input),
                default => throw new RuntimeException("no kind of case {$this->kind()}"),
            }];
        } catch (MailError $error) {
            return ['error' => $error->kind()];
        }
    }

    /** @return array<string, mixed> */
    private static function address(Input $input): array
    {
        $address = $input->any('utf8') === true
            ? Address::parseUtf8($input->text('text'))
            : Address::parse($input->text('text'));

        return ['local' => $address->local, 'domain' => $address->domain, 'ascii' => $address->isAscii()];
    }

    private static function read(string $text, bool $utf8): Mailbox
    {
        return $utf8 ? Mailbox::parseUtf8($text) : Mailbox::parse($text);
    }

    /** @return array<string, mixed> */
    private static function mailbox(Input $input): array
    {
        $mailbox = self::read($input->text('text'), $input->any('utf8') === true);

        return ['name' => $mailbox->name, 'address' => (string) $mailbox->address, 'written' => $mailbox->written()];
    }

    /**
     * @param list<string> $texts
     *
     * @return list<Mailbox>
     */
    private static function mailboxes(array $texts): array
    {
        return array_map(Mailbox::parseUtf8(...), $texts);
    }

    /** @return array<string, mixed> */
    private static function header(Input $input): array
    {
        $name = $input->text('name');
        $text = $input->maybe('text');

        return ['field' => $text === null
            ? Mail::addressField($name, self::mailboxes($input->texts('mailboxes')))
            : Mail::unstructuredField($name, $text)];
    }

    private static function attachment(Input $input): Attachment
    {
        $content = base64_decode($input->text('content_base64'), true);
        $attachment = Attachment::of(
            $input->text('filename'),
            $input->text('type'),
            $content === false ? throw new RuntimeException('no base64') : $content,
        );
        $contentId = $input->maybe('content_id');

        return $contentId === null ? $attachment : $attachment->inline($contentId);
    }

    /** @return array<string, string> */
    private static function part(Attachment $attachment): array
    {
        $url = $attachment->url();

        return $url === null ? ['part' => $attachment->part()] : ['part' => $attachment->part(), 'url' => $url];
    }

    /** @return array<string, mixed> */
    private static function message(Input $input): array
    {
        // Every field is taken before any is read, so a case whose recipients are refused is
        // still read whole.
        $from = $input->text('from');
        $id = $input->text('id');
        $date = $input->text('date');
        $recipients = Recipients::of(
            self::mailboxes($input->texts('to')),
            self::mailboxes($input->texts('cc')),
            self::mailboxes($input->texts('bcc')),
        );
        $message = Message::of(
            Mailbox::parseUtf8($from),
            $recipients,
            MessageId::parse($id),
            new DateTimeImmutable($date),
        );
        $replyTo = $input->maybe('reply_to');
        if ($replyTo !== null) {
            $message = $message->replyTo(Mailbox::parseUtf8($replyTo));
        }
        $subject = $input->maybe('subject');
        if ($subject !== null) {
            $message = $message->subject($subject);
        }
        $text = $input->maybe('text');
        if ($text !== null) {
            $message = $message->text($text);
        }
        $html = $input->maybe('html');
        if ($html !== null) {
            $message = $message->html($html);
        }
        $parent = $input->maybe('in_reply_to');
        $earlier = array_map(MessageId::parse(...), $input->texts('references'));
        if ($parent !== null) {
            $message = $message->inReplyTo(MessageId::parse($parent), $earlier);
        }
        foreach ($input->list('fields') as $field) {
            \assert(\is_array($field) && \is_string($field[0]) && \is_string($field[1]));
            $message = $message->field($field[0], $field[1]);
        }
        if ($input->any('bcc_written') === true) {
            $message = $message->bccWritten();
        }
        foreach ($input->objects('attachments') as $attached) {
            $message = $message->attach(self::attachment($attached));
        }
        $most = $input->has('most') ? $input->number('most') : PHP_INT_MAX;
        $written = $message->written($most);

        return [
            'message' => $written->text(),
            'sender' => (string) $written->envelope->from,
            'recipients' => array_map(strval(...), $written->envelope->to),
        ];
    }

    /** @return array<string, mixed> */
    private static function reply(Input $input): array
    {
        $replies = new Replies();
        $read = [];
        foreach ($input->texts('received') as $piece) {
            $replies->take($piece);
            while (($reply = $replies->reply()) !== null) {
                $read[] = ['code' => $reply->code, 'enhanced' => $reply->enhanced, 'lines' => $reply->lines];
            }
        }

        return ['replies' => $read, 'pending' => $replies->pending()];
    }

    /** @return array<string, mixed> */
    private static function dialogue(Input $input): array
    {
        $opening = match ($input->text('opening')) {
            'tls' => Opening::Tls,
            'starttls' => Opening::StartTls,
            'plain' => Opening::Plain,
            default => throw new RuntimeException('no such opening'),
        };
        $hello = $input->text('hello');
        // Every field is taken before any is read, so a case refused at its start is still read
        // whole.
        $server = $input->texts('server');
        $cleartext = $input->any('cleartext') === true;
        $credentials = $input->has('auth') ? $input->object('auth') : null;
        $mechanism = $credentials?->text('mechanism');
        $username = $credentials?->text('username');
        $password = $credentials?->text('password');
        $enveloped = $input->has('envelope') ? $input->object('envelope') : null;
        $sender = $enveloped?->text('from');
        $receivers = $enveloped?->texts('to');
        $message = $enveloped === null ? null : $input->text('message');
        if ($sender !== null && $receivers !== null && $message !== null) {
            $envelope = Envelope::of(Address::parseUtf8($sender), array_map(Address::parseUtf8(...), $receivers));
            $dialogue = Dialogue::sending($hello, $opening, $envelope, $message);
        } else {
            $dialogue = Dialogue::probing($hello, $opening);
        }
        if ($mechanism !== null && $username !== null && $password !== null) {
            $secret = Secret::named('PASSWORD', $password);
            $dialogue->signingIn(match ($mechanism) {
                'plain' => Auth::plain($username, $secret),
                'login' => Auth::login($username, $secret),
                'xoauth2' => Auth::xoauth2($username, $secret),
                default => throw new RuntimeException('no such mechanism'),
            });
        }
        if ($cleartext) {
            $dialogue->cleartextAllowed();
        }
        $said = [];
        foreach ($server as $piece) {
            try {
                $step = $dialogue->receive($piece);
            } catch (MailError $error) {
                return self::ended($said, 'closed', $error);
            }
            while (true) {
                if ($step->next === Next::Receive) {
                    break;
                }
                if ($step->next === Next::Send) {
                    $said[] = $step->line?->expose();
                    break;
                }
                if ($step->next === Next::StartTls) {
                    $said[] = '[tls]';
                    $step = $dialogue->secured();
                    continue;
                }

                return self::ended($said, 'quit', $step->error ?? $step->reply?->code);
            }
        }

        throw new RuntimeException('the server closed the connection before the session ended');
    }

    /**
     * @param list<?string> $said
     *
     * @return array<string, mixed>
     */
    private static function ended(array $said, string $how, MailError|int|null $outcome): array
    {
        $error = $outcome instanceof MailError ? $outcome : null;

        return [
            'said' => $said,
            'ended' => $how,
            'last' => \is_int($outcome) ? $outcome : null,
            'error' => $error?->kind(),
            'stage' => $error?->stage?->value,
            'code' => $error?->serverCode,
            'enhanced' => $error?->enhanced,
            'recipient' => $error?->recipient,
        ];
    }
}
