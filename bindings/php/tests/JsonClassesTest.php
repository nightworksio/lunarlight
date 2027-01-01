<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Error;
use Lunarlight\Json\Document;
use Lunarlight\Json\Edits;
use Lunarlight\Json\Integers;
use Lunarlight\Json\Itemised;
use Lunarlight\Json\Json;
use Lunarlight\Json\JsonError;
use Lunarlight\Json\JsonNumber;
use Lunarlight\Json\JsonObject;
use Lunarlight\Json\Key;
use Lunarlight\Json\Layout;
use Lunarlight\Json\Limits;
use Lunarlight\Json\LineEnd;
use Lunarlight\Json\NewValue;
use Lunarlight\Json\Node;
use Lunarlight\Json\Pointer;
use Lunarlight\Json\PointerError;
use Lunarlight\Json\PointerKind;
use Lunarlight\Json\Reason;
use Lunarlight\Json\Replacement;
use Lunarlight\Json\Rpc;
use Lunarlight\Json\RpcAnswer;
use Lunarlight\Json\RpcBatched;
use Lunarlight\Json\RpcCall;
use Lunarlight\Json\RpcFailure;
use Lunarlight\Json\RpcFault;
use Lunarlight\Json\RpcFlaw;
use Lunarlight\Json\RpcInvalid;
use Lunarlight\Json\RpcReply;
use Lunarlight\Json\RpcRequest;
use Lunarlight\Json\RpcVersion;
use Lunarlight\Json\Session;
use Lunarlight\Problem\Code;
use Lunarlight\Problem\Explain;
use Lunarlight\Problem\Problem;
use Lunarlight\Tests\Support\Tables;
use Lunarlight\Units\TimeUnit;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use TypeError;
use ValueError;

/**
 * The classes of `Lunarlight\Json\`, for what the vectors do not ask: the crate's bounds, a text that
 * is not UTF-8, what a value says as PHP's values, a node's key, children and pointer, the layout and
 * what refuses one, a path or a value that is not one, a refusal's fields and what each refusal and
 * each invalid envelope explains, and the JSON-RPC classes' own methods.
 */
final class JsonClassesTest extends TestCase
{
    /** What to do about a text that is not whole. */
    private const string REPAIR = 'Check the file at that line, or ask for a copy that is whole.';

    public function testTheBoundsAreTheCrates(): void
    {
        $limits = Tables::of('json')['LIMITS'];
        self::assertIsArray($limits);
        self::assertSame([$limits['bytes'], $limits['depth']], [Limits::MOST_BYTES, Limits::MOST_DEPTH]);
        $own = new Limits();
        self::assertSame([Limits::MOST_BYTES, Limits::MOST_DEPTH], [$own->mostBytes(), $own->mostDepth()]);
        self::assertSame([3, 2], [new Limits()->bytes(3)->mostBytes(), new Limits()->depth(2)->mostDepth()]);
        self::assertSame(Tables::of('json')['MOST_INDENT'], Layout::MOST_INDENT);
    }

    public function testALimitBelowZeroIsRefused(): void
    {
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage('a limit is a count from 0, not -1');
        new Limits()->depth(-1);
    }

    public function testATextThatIsNotUtf8IsRefusedAtItsFirstByteThatIsNoCharacter(): void
    {
        try {
            Json::parse("[\"a\",\n\"\xFF\"]");
            self::fail('a text that is not UTF-8 was read');
        } catch (JsonError $refused) {
            self::assertSame(['unexpected', Reason::Unexpected, 7, 2, null], [
                $refused->kind(),
                $refused->reason,
                $refused->at,
                $refused->textLine,
                $refused->limit,
            ]);
            self::assertSame(Reason::Unexpected, $refused->reason());
        }
        try {
            Json::parse("\"\xFF\"", new Limits()->bytes(2));
            self::fail('a text past the limits was read');
        } catch (JsonError $refused) {
            self::assertSame(['too_large', 2], [$refused->kind(), $refused->limit]);
        }
        try {
            Json::parse("\"\xFF\"", new Limits()->bytes(3));
            self::fail('a text that is not UTF-8 was read');
        } catch (JsonError $refused) {
            self::assertSame(['unexpected', 1], [$refused->kind(), $refused->at], 'a text of the most bytes is read');
        }
    }

    public function testATooDeepTextSaysItsLimit(): void
    {
        try {
            Json::parse('[[1]]', new Limits()->depth(1));
            self::fail('a text past its depth was read');
        } catch (JsonError $refused) {
            self::assertSame([Reason::TooDeep, 1, 'line 1: the text nests deeper than 1'], [
                $refused->reason,
                $refused->limit,
                $refused->getMessage(),
            ]);
            self::assertSame(
                [
                    'id' => 'lines.on_line',
                    'arguments' => [
                        'line' => 1,
                        'fault' => ['id' => 'said.refused.too_deep', 'arguments' => ['limit' => 1]],
                    ],
                ],
                $refused->said(),
            );
        }
    }

    public function testAValueIsReadAsPhpsValues(): void
    {
        $value = Json::read('{"a": [1, "x"], "b": {"c": 1}, "d": null}');
        self::assertInstanceOf(JsonObject::class, $value);
        self::assertTrue($value->has('d'));
        self::assertNull($value->member('d'));
        self::assertFalse($value->has('z'));
        self::assertNull($value->member('z'));
        $members = $value->members();
        self::assertSame(['a', 'b', 'd'], array_column($members, 0));
        $list = $members[0][1];
        self::assertIsArray($list);
        self::assertSame('x', $list[1]);
        $inner = $value->member('b');
        self::assertInstanceOf(JsonObject::class, $inner);
        $one = $inner->member('c');
        self::assertInstanceOf(JsonNumber::class, $one);
        self::assertSame('1', $one->written());
    }

    public function testAListIsReadAsAListWhateverItsDepth(): void
    {
        $value = Json::parse('[1, "x", true, null, [[2.50]]]')->value();
        self::assertIsArray($value);
        self::assertCount(5, $value);
        self::assertSame(['x', true, null], [$value[1], $value[2], $value[3]]);
        self::assertInstanceOf(JsonNumber::class, $value[0]);
        $nested = $value[4];
        self::assertIsArray($nested);
        self::assertIsArray($nested[0]);
        self::assertInstanceOf(JsonNumber::class, $nested[0][0]);
        self::assertSame('2.50', $nested[0][0]->written());
        self::assertSame([true, false], Json::parse('[true, false]')->value());
        $deep = str_repeat('[', 5000) . str_repeat(']', 5000);
        self::assertIsArray(Json::parse($deep, new Limits()->depth(5000))->value());
    }

    public function testAKeyTwiceRefusesTheValueButNotTheDocument(): void
    {
        $document = Json::parse('{"a": 1, "a": 2}');
        self::assertSame([[[1, 4], [9, 12]]], $document->duplicates);
        self::assertTrue($document->values()[1]->shadowed);
        $kept = Json::parse('{"a": 1, "b": 2, "a": "later"}')->root()->value();
        self::assertInstanceOf(JsonObject::class, $kept);
        self::assertSame('later', $kept->member('a'));
        $members = $kept->members();
        self::assertSame(['a', 'b'], array_column($members, 0));
        self::assertSame('later', $members[0][1]);
        $this->expectException(JsonError::class);
        $this->expectExceptionMessage('line 1: an object has a key more than once');
        $document->value();
    }

    public function testBytesAreReadAsOneObjectWithEachKeyOnce(): void
    {
        $read = Json::parseObject("\xEF\xBB\xBF {\"a\": [1]}", new Limits()->bytes(16)->depth(2));
        self::assertSame([4, 14], $read->root()->span);
        foreach (
            [
                ["{\n\"\xC3\": 1}", Reason::Unexpected, 3, 2],
                ['{"a": 1, "a": 2}', Reason::Repeated, 9, 1],
                ["\n [1]", Reason::NotAnObject, 2, 2],
            ] as [$bytes, $reason, $at, $line]
        ) {
            try {
                Json::parseObject($bytes);
                self::fail('bytes that are no one object were read');
            } catch (JsonError $refused) {
                self::assertSame(
                    [$reason, $at, $line],
                    [$refused->reason, $refused->at, $refused->textLine],
                );
            }
        }
    }

    public function testANodeSaysItsKeyItsChildrenItsPathAndItsPointer(): void
    {
        $document = Json::parse('{"ab": {"c/d": [7, "w"]}}');
        $root = $document->root();
        self::assertSame(['object', [0, 25], false, null, ''], [
            $root->kind,
            $root->span,
            $root->shadowed,
            $root->key(),
            $root->name(),
        ]);
        [$inner] = $root->children();
        $key = $inner->key();
        self::assertNotNull($key);
        self::assertSame(['ab', [1, 5], 'ab'], [$key->name(), $key->span, $inner->name()]);
        [$list] = $inner->children();
        [$seven, $w] = $list->children();
        self::assertSame(['ab', 'c/d', 1], $w->path());
        self::assertSame('/ab/c~1d/1', (string) $w->pointer());
        self::assertSame(['7', 'w'], [$seven->said(), $w->said()]);
        self::assertSame([], $seven->children());
        self::assertSame('7000000000', $seven->nanoseconds(TimeUnit::Second));
        self::assertNull($w->nanoseconds(TimeUnit::Second));
        self::assertSame($w->span, $document->pointed(Pointer::parse('/ab/c~1d/1'))?->span);
        self::assertNull($document->pointed(Pointer::root()->child('x')));
        self::assertSame('{"c/d":[7,"w"]}', $inner->canonical());
    }

    public function testACanonicalFormTakesIntegersAsAsked(): void
    {
        $document = Json::parse('9007199254740993');
        self::assertSame('9007199254740992', $document->canonical(Integers::Rounded));
        $this->expectException(JsonError::class);
        $document->canonical();
    }

    public function testAPointerIsReadWithinItsLimitsAndWrittenBack(): void
    {
        $pointer = Pointer::parse('/a~0b/~1');
        self::assertSame(['a~b', '/'], $pointer->tokens());
        self::assertFalse($pointer->isRoot());
        self::assertTrue(Pointer::root()->isRoot());
        try {
            Pointer::parse('a');
            self::fail('a pointer not rooted was read');
        } catch (PointerError $refused) {
            self::assertSame([PointerKind::Rooted, 'rooted', 0], [$refused->reason, $refused->kind(), $refused->at]);
            self::assertSame(PointerKind::Rooted, $refused->reason());
            self::assertSame(
                [
                    'id' => 'said.joined.at_byte',
                    'arguments' => ['what' => ['id' => 'json.pointer.rooted', 'arguments' => []], 'at' => 0],
                ],
                $refused->said(),
            );
        }
    }

    public function testALayoutIsANumberOfSpacesOrATab(): void
    {
        $layout = new Layout();
        self::assertSame([2, LineEnd::Lf], [$layout->indent, $layout->lineEnd]);
        $layout = new Layout('tab', LineEnd::CrLf);
        self::assertSame(['tab', LineEnd::CrLf], [$layout->indent, $layout->lineEnd]);
        self::assertSame("[\n\t1\n]", NewValue::array([NewValue::number('1')])->indented('tab'));
        self::assertSame(Layout::MOST_INDENT, new Layout(Layout::MOST_INDENT)->indent);
        $sixteen = NewValue::array([NewValue::null()])->indented(Layout::MOST_INDENT);
        self::assertSame("[\n" . str_repeat(' ', 16) . "null\n]", $sixteen);
        $wide = [
            static fn(): mixed => new Layout(Layout::MOST_INDENT + 1),
            static fn(): mixed => NewValue::null()->indented(Layout::MOST_INDENT + 1),
            static fn(): mixed => NewValue::null()->indented(PHP_INT_MAX),
        ];
        foreach ($wide as $made) {
            try {
                $made();
                self::fail('an indent past sixteen spaces was taken');
            } catch (JsonError $refused) {
                self::assertSame(
                    [Reason::TooWide, 'too_wide', 0, 1, 16, 'line 1: an indent is wider than 16 spaces'],
                    [
                        $refused->reason,
                        $refused->kind(),
                        $refused->at,
                        $refused->textLine,
                        $refused->limit,
                        $refused->getMessage(),
                    ],
                );
            }
        }
        foreach ([-1, 'tabs'] as $wrong) {
            try {
                new Layout($wrong);
                self::fail('an indent that is none was taken');
            } catch (ValueError) {
                self::addToAssertionCount(1);
            }
        }
        $this->expectException(TypeError::class);
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        NewValue::null()->indented(1.5);
    }

    public function testANumberIsMadeOnlyWhereJsonSpellsOne(): void
    {
        foreach (['0', '-0', '12', '1.50', '6.02e23', '1E-5'] as $written) {
            self::assertSame($written, NewValue::number($written)->compact());
            self::assertSame($written, new JsonNumber($written)->written());
        }
        $made = [
            static fn(string $written): mixed => NewValue::number($written),
            static fn(string $written): mixed => new JsonNumber($written),
        ];
        foreach (['01', '+1', '1.', '', ' 1', "1\n", '1,"admin":true'] as $written) {
            foreach ($made as $make) {
                try {
                    $make($written);
                    self::fail("{$written} was taken as a number");
                } catch (JsonError $refused) {
                    self::assertSame(
                        [Reason::Spelling, 0, 1, null],
                        [$refused->reason, $refused->at, $refused->textLine, $refused->limit],
                    );
                    self::assertStringNotContainsString('admin', $refused->getMessage());
                }
            }
        }
    }

    public function testASessionCompactsUnlessToldNotToAndAnswersAlike(): void
    {
        $given = '{"secret": "s", "b": 2}';
        $compacted = new Session($given);
        $kept = new Session($given, null, null, false);
        $long = NewValue::string(str_repeat('x', 1024));
        foreach ([$compacted, $kept] as $session) {
            $session->set(['b'], NewValue::string('kept'));
            for ($round = 0; $round < 50; $round++) {
                $session->set(['secret'], $long);
                $session->set(['secret'], NewValue::string('s'));
            }
            self::assertSame($given, $session->original());
            self::assertSame('{"secret": "s", "b": "kept"}', $session->text());
            $only = $session->edits()->replacements();
            self::assertCount(1, $only);
            self::assertSame([[21, 22], '"kept"'], [$only[0]->range, $only[0]->text()]);
        }
    }

    public function testAValueToWriteIsMadeOfValuesToWrite(): void
    {
        self::assertSame(
            '{"a":["x","y"],"a":true,"b":null}',
            NewValue::object([
                ['a', NewValue::strings(['x', 'y'])],
                ['a', NewValue::bool(true)],
                ['b', NewValue::null()],
            ])->compact(),
        );
        self::assertSame('{"c": 1}', NewValue::raw('{"c": 1}')->compact());
        foreach ([
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): NewValue => NewValue::array(['x']),
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): NewValue => NewValue::object([['a']]),
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            static fn(): NewValue => NewValue::object([[1, NewValue::null()]]),
        ] as $wrong) {
            try {
                $wrong();
                self::fail('a value that is none was taken');
            } catch (TypeError) {
                self::addToAssertionCount(1);
            }
        }
    }

    public function testAPathIsKeysAndIndexesFromZero(): void
    {
        $document = Json::parse('{"a": [1]}');
        self::assertSame('{"a": [2]}', $document->set(['a', 0], NewValue::number('2'))->apply('{"a": [1]}'));
        self::assertFalse($document->set(['a', 0], NewValue::number('2'))->isEmpty());
        try {
            $document->set(['a', -1], NewValue::null());
            self::fail('an index below zero was taken');
        } catch (ValueError $refused) {
            self::assertSame('an index is a count from 0, not -1', $refused->getMessage());
        }
        try {
            $document->insertAt([], -1, 'b', NewValue::null());
            self::fail('an index below zero was taken');
        } catch (ValueError) {
            self::addToAssertionCount(1);
        }
        $this->expectException(TypeError::class);
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        $document->remove([1.5]);
    }

    public function testChangesThatDoNotFitTheTextAreRefused(): void
    {
        $edits = Json::parse('{"a": 1}')->set(['a'], NewValue::number('2'));
        $this->expectException(JsonError::class);
        $edits->apply('');
    }

    public function testASessionKeepsTheTextItWasGiven(): void
    {
        $session = new Session('{}', null, new Layout(4));
        self::assertTrue($session->edits()->isEmpty());
        $session->put(['a', 'b'], NewValue::string('c'));
        self::assertSame('{}', $session->original());
        self::assertSame("{\n    \"a\": {\n        \"b\": \"c\"\n    }\n}", $session->text());
        try {
            $session->insert([], 'a', NewValue::null());
            self::fail('a key twice was inserted');
        } catch (JsonError $refused) {
            self::assertSame(Reason::KeyExists, $refused->reason);
        }
        $session->rename(['a'], 'z');
        $session->set(['z', 'b'], NewValue::bool(true));
        self::assertSame("{\n    \"z\": {\n        \"b\": true\n    }\n}", $session->text());
        $session->insertAt(['z'], 0, 'y', NewValue::bool(false));
        $session->remove(['z', 'b']);
        self::assertStringContainsString('"y": false', $session->text());
        self::assertStringNotContainsString('"b"', $session->text());
        self::assertSame($session->text(), $session->edits()->apply('{}'));
        $this->expectException(JsonError::class);
        new Session('{');
    }

    /** @return iterable<string, array{string, string}> */
    public static function textsByTheirLineEnds(): iterable
    {
        yield 'a line feed first, of two kinds' => ["{\n}\r\n", "{\n  \"a\": null\n}\r\n"];
        yield 'a CRLF first, of two kinds' => ["{\r\n}\n", "{\r\n  \"a\": null\r\n}\n"];
        yield 'a lone return, which is no line end' => ["{\r}\n", "{\n  \"a\": null\n}\n"];
        yield 'a lone return before a CRLF' => ["{\r}\r\n", "{\r\n  \"a\": null\r\n}\r\n"];
        yield 'no line end' => ['{}', "{\n  \"a\": null\n}"];
        yield 'a return at the very end' => ["{}\r", "{\n  \"a\": null\n}\r"];
        yield 'a return and a line feed after the value' => ["{}\r\n", "{\r\n  \"a\": null\r\n}\r\n"];
    }

    #[DataProvider('textsByTheirLineEnds')]
    public function testWhatIsAddedTakesTheLineEndOfTheTextsFirstLine(string $text, string $filled): void
    {
        $session = new Session($text);
        $session->put(['a'], NewValue::null());
        self::assertSame($filled, $session->text());
    }

    public function testJsonRpcsOwnMethods(): void
    {
        $call = new RpcCall(RpcVersion::Two, 'sum');
        self::assertTrue($call->isNotification());
        self::assertFalse($call->withId(new JsonNumber('1'))->isNotification());
        self::assertTrue(new RpcCall(RpcVersion::One, 'sum')->withId(null)->isNotification());
        self::assertSame(
            '{"jsonrpc":"2.0","method":"sum","params":{"a":1},"id":"x"}',
            $call->withNamed([['a', NewValue::number('1')]])->withId('x')->compact(),
        );
        $codes = [
            RpcFailure::parseError()->code,
            RpcFailure::invalidRequest()->code,
            RpcFailure::methodNotFound()->code,
            RpcFailure::invalidParams()->code,
            RpcFailure::internalError()->code,
        ];
        // What the factories make is the code JSON-RPC names, and the constant of it, at once.
        self::assertSame(
            [
                [-32_700, -32_600, -32_601, -32_602, -32_603],
                [
                    RpcFailure::PARSE_ERROR,
                    RpcFailure::INVALID_REQUEST,
                    RpcFailure::METHOD_NOT_FOUND,
                    RpcFailure::INVALID_PARAMS,
                    RpcFailure::INTERNAL_ERROR,
                ],
            ],
            [$codes, $codes],
        );
        self::assertSame('Method not found', RpcFailure::methodNotFound()->message());
        self::assertSame('["a","b"]', Rpc::batch(['"a"', '"b"']));
        self::assertNull(Rpc::batch([]));
        $read = Rpc::requests(Json::parse('[{"jsonrpc": "2.0", "method": "a", "id": 1}, 7]'));
        self::assertTrue($read->isBatch);
        [$request, $invalid] = $read->items();
        self::assertInstanceOf(RpcRequest::class, $request);
        self::assertInstanceOf(JsonNumber::class, $request->id());
        self::assertTrue($request->hasId());
        self::assertNull($request->params());
        self::assertInstanceOf(RpcInvalid::class, $invalid);
        self::assertSame([RpcFlaw::NotAnObject, false], [$invalid->reason, $invalid->hasId()]);
        [$versioned] = Rpc::requests(Json::parse('{"jsonrpc": "3.0", "method": "a", "id": 1}'))->items();
        self::assertInstanceOf(RpcInvalid::class, $versioned);
        self::assertSame(RpcFlaw::Version, $versioned->reason);
        self::assertSame(
            '{"jsonrpc":"2.0","error":{"code":-32600,"message":"Invalid Request"},"id":null}',
            $invalid->reply(),
        );
        $this->expectException(TypeError::class);
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        $call->withId(1);
    }

    /** @return array<string, array{Closure(): mixed, string, string, string}> */
    public static function refusals(): array
    {
        $unread = ['The JSON cannot be read.', 'Nothing in the file was read.', self::REPAIR];
        $larger = [
            'The JSON is larger than this application takes.',
            'The file is larger in one place than this application reads or writes.',
            'Check that it is the file you meant, and split it if it is.',
        ];
        $unchanged = ['The JSON cannot be changed.', 'The file was left as it was.'];
        $path = 'Name a value the file has, by every key and index that leads to it.';
        $twice = [
            'An object in the JSON has a key more than once.',
            'Nothing was read, hashed or signed from it.',
            'Give each member of an object a key of its own.',
        ];
        $uncanonical = [
            'The JSON has no canonical form.',
            'Nothing was hashed or signed.',
            'Write the number as a string, which is kept as it is written.',
        ];
        $document = static fn(): Document => Json::parse('{"a": [1], "b": 2, "b": 3}');

        return [
            'end' => [static fn(): mixed => Json::parse(''), ...$unread],
            'unexpected' => [static fn(): mixed => Json::parse('[1,]'), ...$unread],
            'number' => [static fn(): mixed => Json::parse('01'), ...$unread],
            'escape' => [static fn(): mixed => Json::parse('"\\x"'), ...$unread],
            'surrogate' => [static fn(): mixed => Json::parse('"\\udc00"'), ...$unread],
            'control' => [static fn(): mixed => Json::parse("\"\u{1}\""), ...$unread],
            'trailing' => [static fn(): mixed => Json::parse('1 2'), ...$unread],
            'too_large' => [static fn(): mixed => Json::parse('[]', new Limits()->bytes(1)), ...$larger],
            'too_deep' => [static fn(): mixed => Json::parse('[[]]', new Limits()->depth(1)), ...$larger],
            'no_path' => [static fn(): mixed => $document()->set(['c'], NewValue::null()), ...$unchanged, $path],
            'mismatch' => [static fn(): mixed => $document()->set([0], NewValue::null()), ...$unchanged, $path],
            'key_exists' => [
                static fn(): mixed => $document()->insert([], 'a', NewValue::null()),
                ...$unchanged,
                'Choose a key the object does not have, or change the value it has.',
            ],
            'duplicate_key' => [
                static fn(): mixed => $document()->rename(['b'], 'c'),
                ...$unchanged,
                'Take out the other members with that key first.',
            ],
            'spelling' => [
                static fn(): mixed => $document()->set(['a'], NewValue::number('01')),
                ...$unchanged,
                'Spell the number as JSON does, such as 12, -0.5 or 6.02e23, and give a raw value as one JSON value'
                    . ' with nothing around it.',
            ],
            'range' => [
                static fn(): mixed => Json::parse('{"a": 1}')->set(['a'], NewValue::number('2'))->apply(''),
                ...$unchanged,
                'Apply the edits to the text they were planned on.',
            ],
            'repeated' => [static fn(): mixed => Json::parse('{"a": 1, "a": 2}')->canonical(), ...$twice],
            'overflow' => [static fn(): mixed => Json::parse('1e400')->canonical(), ...$uncanonical],
            'inexact' => [static fn(): mixed => Json::parse('9007199254740993')->canonical(), ...$uncanonical],
            'not_an_object' => [
                static fn(): mixed => Json::parseObject('[1]'),
                'The JSON is not an object.',
                'Nothing in the file was read.',
                'Send one JSON object, whose members are named.',
            ],
            'too_wide' => [
                static fn(): mixed => new Layout(17),
                ...$unchanged,
                'Indent each level by 16 spaces or fewer, or by a tab.',
            ],
        ];
    }

    /** @param Closure(): mixed $call */
    #[DataProvider('refusals')]
    public function testEachRefusalExplainsItselfAsTheCrateDoes(
        Closure $call,
        string $what,
        string $means,
        string $todo,
    ): void {
        $refused = null;
        try {
            $call();
        } catch (JsonError $thrown) {
            $refused = $thrown;
        }
        self::assertInstanceOf(JsonError::class, $refused);
        $explained = self::explain($refused);

        self::assertSame(
            ['ACME_E0014', $what, $means, $todo, $refused->getMessage()],
            [$explained->code->code, $explained->what, $explained->means, $explained->todo, $explained->detail()],
        );
        self::assertSame($this->dataName(), $refused->kind());
    }

    public function testEachPointerRefusedExplainsItselfAsTheCrateDoes(): void
    {
        $larger = [
            'The JSON Pointer is larger than this application takes.',
            "Name a value nearer the document's root, or raise the limits.",
        ];
        $unread = [
            'The JSON Pointer could not be read.',
            'Write it from `/`, with a `~` in a key as `~0` and a `/` as `~1`.',
        ];
        $refusals = [
            'too_long' => ['/abc', new Limits()->bytes(2), ...$larger],
            'too_deep' => ['/a/b', new Limits()->depth(1), ...$larger],
            'rooted' => ['a', null, ...$unread],
            'escape' => ['/~2', null, ...$unread],
        ];

        foreach ($refusals as $kind => [$text, $limits, $what, $todo]) {
            $refused = null;
            try {
                Pointer::parse($text, $limits);
            } catch (PointerError $thrown) {
                $refused = $thrown;
            }
            self::assertInstanceOf(PointerError::class, $refused, $kind);
            $explained = self::explain($refused);
            self::assertSame(
                [$kind, 'ACME_E0014', $what, 'Nothing is found, read or changed by it.', $todo],
                [$refused->kind(), $explained->code->code, $explained->what, $explained->means, $explained->todo],
            );
            self::assertSame($refused->getMessage(), $explained->detail());
        }
    }

    public function testEachInvalidEnvelopeExplainsItselfAsTheCrateDoes(): void
    {
        $requests = static fn(string $text): RpcBatched => Rpc::requests(Json::parse($text));
        $answers = static fn(string $text): RpcBatched => Rpc::answers(Json::parse($text));
        $flaws = [
            'not_an_object' => [$requests('[1]'), 'Send each request or answer as one JSON object.'],
            'repeated' => [
                $requests('{"jsonrpc":"2.0","method":"a","method":"b","id":1}'),
                'Give each member of the envelope a key of its own.',
            ],
            'version' => [
                $requests('{"jsonrpc":"1.1","method":"ping","id":"x"}'),
                'Write the version as "jsonrpc": "2.0", or leave it out for an envelope of 1.0.',
            ],
            'method' => [$requests('{"jsonrpc":"2.0","method":1}'), 'Name the method as a string.'],
            'params' => [
                $requests('{"jsonrpc":"2.0","method":"a","params":"b","id":1}'),
                'Give the parameters as an array, or in 2.0 as an object; a request of 1.0 gives them always.',
            ],
            'id' => [
                $requests('{"jsonrpc":"2.0","method":"a","id":{"n":1}}'),
                'Give the id as a string, a number or null.',
            ],
            'outcome' => [
                $answers('{"jsonrpc":"2.0","result":1,"error":null,"id":1}'),
                'Answer with a result or an error, and never both.',
            ],
            'error' => [
                $answers('{"jsonrpc":"2.0","error":"no","id":1}'),
                'Give the error as an object with an integer code and a string message.',
            ],
            'empty' => [$requests(' [ ]'), 'Send a batch of one envelope or more.'],
        ];
        self::assertSame(
            array_map(static fn(RpcFlaw $flaw): string => $flaw->value, RpcFlaw::cases()),
            array_keys($flaws),
        );

        foreach ($flaws as $flaw => [$batched, $todo]) {
            $invalid = $batched->items()[0];
            self::assertInstanceOf(RpcInvalid::class, $invalid, $flaw);
            $explained = self::explain($invalid);
            self::assertSame(
                [
                    $flaw,
                    'ACME_E0014',
                    'The JSON-RPC envelope cannot be read.',
                    'Nothing was called or answered by it.',
                    $todo,
                ],
                [$invalid->kind(), $explained->code->code, $explained->what, $explained->means, $explained->todo],
            );
            self::assertStringStartsWith('the envelope is no JSON-RPC one: ', (string) $explained->detail());
            self::assertStringEndsWith(", at byte {$invalid->at}", (string) $explained->detail());
        }
    }

    public function testAListIsReadItemByItem(): void
    {
        $read = Json::itemised('{"next":"s2","events":[{"id":1},{"id":},7]}', ['events']);

        self::assertSame(2, $read->count());
        self::assertSame('{"id":1}', $read->item(0)->text());
        self::assertSame('{"next":"s2","events":[[0],[1],7]}', $read->outer()->text());
        // Each call answers the same text, and what is planned on it is held to the limits it had.
        self::assertCount(2, $read->outer()->root()->children());
        try {
            $read->item(1);
            self::fail('an item that is no JSON was read');
        } catch (JsonError $refused) {
            self::assertSame([Reason::Unexpected, 6], [$refused->reason, $refused->at]);
        }
        foreach ([-1, 2] as $place) {
            try {
                $read->item($place);
                self::fail("an item is at {$place}");
            } catch (ValueError) {
                self::assertSame(2, $read->count());
            }
        }
        self::assertSame(0, Json::itemised('[]', [])->count());

        $this->expectException(TypeError::class);
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        Json::itemised('[]', [1.5]);
    }

    public function testWhatOnlyTheExtensionMakesIsNotMadeElsewhere(): void
    {
        $classes = [
            Json::class,
            Document::class,
            Itemised::class,
            Node::class,
            Key::class,
            JsonObject::class,
            NewValue::class,
            Edits::class,
            Replacement::class,
            Pointer::class,
            JsonError::class,
            PointerError::class,
            Rpc::class,
            RpcRequest::class,
            RpcFault::class,
            RpcAnswer::class,
            RpcInvalid::class,
            RpcBatched::class,
            RpcReply::class,
        ];
        foreach ($classes as $class) {
            $scope = self::class;
            self::assertSame("Call to private {$class}::__construct() from scope {$scope}", self::made($class));
        }
    }

    /** `error`, explained as the problem `ACME_E0014`, through the interface alone. */
    private static function explain(Explain $error): Problem
    {
        return $error->explain(Code::declare(
            'ACME_E0014',
            422,
            'No file',
            'Send another file.',
            'https://acme.example/errors',
        ));
    }

    /** What making an object of `class` from outside the extension throws, by its message. */
    private static function made(string $class): string
    {
        try {
            new $class();
        } catch (Error $refused) {
            return $refused->getMessage();
        }
        self::fail("{$class} was made");
    }
}
