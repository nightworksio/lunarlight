<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\Tests;

use Lunarlight\ActivityPub\ActivityPubError;
use PHPUnit\Framework\TestCase;

/**
 * What an error says: the sentence of its reason, the status a server answered, or why a signature was
 * refused, and the kind a caller tells it by.
 */
final class ErrorTest extends TestCase
{
    public function testAReasonIsSaidInItsSentenceAndKeptAsItsKind(): void
    {
        $error = new ActivityPubError('not_json');
        self::assertSame('the document is not JSON', $error->getMessage());
        self::assertSame('not_json', $error->kind);
        self::assertNull($error->status);
    }

    public function testAStatusIsSaidAfterItsSentence(): void
    {
        $error = new ActivityPubError('status', 404);
        self::assertSame('the server did not answer with a success (404)', $error->getMessage());
        self::assertSame(404, $error->status);
    }

    public function testASignatureIsRefusedWithItsOwnSentenceAndKind(): void
    {
        $error = ActivityPubError::signature('expired', 'the signature is too old');
        self::assertSame("the delivery's signature is refused: the signature is too old", $error->getMessage());
        self::assertSame('signature', $error->reason);
        self::assertSame('expired', $error->kind);
    }

    public function testAReasonWithNoSentenceIsSaidAsItIs(): void
    {
        self::assertSame('odd', new ActivityPubError('odd')->getMessage());
    }
}
