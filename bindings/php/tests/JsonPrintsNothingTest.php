<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Json;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Nothing a class of `Lunarlight\Json\` holds can be printed (AGENTS.md rule 3), as
 * {@see Printing::showsNothing()} prints it, and NothingPrintsTest holds every class the extension
 * registers to a test of its component. The credentials here are made up, and spelled in two halves
 * so that no scanner reads them as real ones.
 */
final class JsonPrintsNothingTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /**
     * Every class of `Lunarlight\Json\` the extension registers objects of, each made holding a
     * credential wherever it can hold one, with the text it holds that nothing may show; or `null`
     * for a class that has static methods alone, of which no object is made.
     *
     * @return array<string, array{0: (Closure(): object)|null, 1?: string}>
     */
    public static function made(): array
    {
        return [
            // What a document says may be a credential, and is told by methods alone, so that
            // a dump shows where a value is and not what it says. A refusal names the byte, never
            // the text.
            Json\JsonError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Json\Json::parse('{"' . self::SECRET)),
                self::SHOWN,
            ],
            Json\PointerError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Json\Pointer::parse(self::SECRET)),
                self::SHOWN,
            ],
            Json\Limits::class => [static fn(): object => new Json\Limits()],
            Json\Layout::class => [static fn(): object => new Json\Layout(), self::SHOWN],
            Json\Json::class => [null, self::SHOWN],
            Json\Document::class => [static fn(): object => self::json(), self::SHOWN],
            Json\Itemised::class => [
                static fn(): object => Json\Json::itemised('[{"a":"' . self::SECRET . '"}]', []),
                self::SHOWN,
            ],
            Json\Node::class => [static fn(): object => self::json()->values()[1], self::SHOWN],
            Json\Key::class => [
                static fn(): object => Printing::present(self::json()->values()[1]->key()),
                self::SHOWN,
            ],
            Json\JsonNumber::class => [static fn(): object => new Json\JsonNumber('12'), self::SHOWN],
            Json\JsonObject::class => [
                static function (): object {
                    $value = self::json()->value();
                    self::assertInstanceOf(Json\JsonObject::class, $value);

                    return $value;
                },
                self::SHOWN,
            ],
            Json\Pointer::class => [static fn(): object => Json\Pointer::root()->child(self::SECRET), self::SHOWN],
            Json\NewValue::class => [static fn(): object => Json\NewValue::string(self::SECRET), self::SHOWN],
            Json\Edits::class => [static fn(): object => self::edits(), self::SHOWN],
            Json\Replacement::class => [static fn(): object => self::edits()->replacements()[0], self::SHOWN],
            Json\Session::class => [
                static fn(): object => new Json\Session('{"token": "' . self::SECRET . '"}'),
                self::SHOWN,
            ],
            Json\RpcCall::class => [
                static fn(): object => new Json\RpcCall(Json\RpcVersion::Two, self::SECRET)
                    ->withPositional([Json\NewValue::string(self::SECRET)])
                    ->withId(self::SECRET),
                self::SHOWN,
            ],
            Json\RpcFailure::class => [
                static fn(): object => new Json\RpcFailure(1, self::SECRET)
                    ->withData(Json\NewValue::string(self::SECRET)),
                self::SHOWN,
            ],
            Json\RpcReply::class => [
                static fn(): object => Json\RpcReply::result(
                    Json\RpcVersion::Two,
                    self::SECRET,
                    Json\NewValue::string(self::SECRET),
                ),
                self::SHOWN,
            ],
            Json\RpcRequest::class => [
                static fn(): object => self::rpc(
                    Json\Rpc::requests(Json\Json::parse(
                        '{"jsonrpc": "2.0", "method": "a", "params": ["' . self::SECRET . '"], "id": "'
                            . self::SECRET . '"}',
                    )),
                ),
                self::SHOWN,
            ],
            Json\RpcAnswer::class => [static fn(): object => self::rpc(self::answers()), self::SHOWN],
            Json\RpcFault::class => [
                static fn(): object => Printing::present(self::answer()->fault()),
                self::SHOWN,
            ],
            Json\RpcInvalid::class => [
                static fn(): object => self::rpc(
                    Json\Rpc::requests(Json\Json::parse('{"jsonrpc": "2.0", "id": "' . self::SECRET . '"}')),
                ),
                self::SHOWN,
            ],
            Json\RpcBatched::class => [static fn(): object => self::answers(), self::SHOWN],
            Json\Rpc::class => [null, self::SHOWN],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string ...$held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, ...$held);
    }

    /** A document whose member holds a credential, as its key and as its value. */
    private static function json(): Json\Document
    {
        return Json\Json::parse('{"' . self::SECRET . '": "' . self::SECRET . '"}');
    }

    /** Changes that put a credential into a text. */
    private static function edits(): Json\Edits
    {
        return Json\Json::parse('{}')->insert([], self::SECRET, Json\NewValue::string(self::SECRET));
    }

    /** The answer of an error whose message and data hold a credential. */
    private static function answers(): Json\RpcBatched
    {
        return Json\Rpc::answers(Json\Json::parse(
            '{"jsonrpc": "2.0", "error": {"code": 1, "message": "' . self::SECRET . '", "data": "'
                . self::SECRET . '"}, "id": "' . self::SECRET . '"}',
        ));
    }

    /** The one envelope `read` holds. */
    private static function rpc(Json\RpcBatched $read): object
    {
        return $read->items()[0];
    }

    /** The one answer `answers()` holds. */
    private static function answer(): Json\RpcAnswer
    {
        $answer = self::rpc(self::answers());
        self::assertInstanceOf(Json\RpcAnswer::class, $answer);

        return $answer;
    }
}
