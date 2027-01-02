<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Json\Document;
use Lunarlight\Json\Edits;
use Lunarlight\Json\Integers;
use Lunarlight\Json\Json;
use Lunarlight\Json\JsonError;
use Lunarlight\Json\JsonNumber;
use Lunarlight\Json\Layout;
use Lunarlight\Json\Limits;
use Lunarlight\Json\LineEnd;
use Lunarlight\Json\NewValue;
use Lunarlight\Json\Node;
use Lunarlight\Json\Pointer;
use Lunarlight\Json\PointerError;
use Lunarlight\Json\Replacement;
use Lunarlight\Json\Rpc;
use Lunarlight\Json\RpcAnswer;
use Lunarlight\Json\RpcBatched;
use Lunarlight\Json\RpcCall;
use Lunarlight\Json\RpcFailure;
use Lunarlight\Json\RpcInvalid;
use Lunarlight\Json\RpcReply;
use Lunarlight\Json\RpcRequest;
use Lunarlight\Json\RpcVersion;
use Lunarlight\Json\Session;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;
use Lunarlight\Units\TimeUnit;
use RuntimeException;
use stdClass;

/**
 * Every vector under `vectors/json/`, answered by the extension's classes as the crate's own runner
 * answers it. A case's kind is told by its directory; the shapes are written at the head of
 * `crates/lunarlight-json/tests/vectors.rs`.
 */
final class JsonVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'json';

    protected function answer(Input $input): array
    {
        $case = (string) $this->dataName();

        try {
            return ['ok' => match (explode('/', $case)[0]) {
                'parse' => self::read(self::document($input)),
                'edit' => self::edited($input),
                'session' => self::session($input),
                'number' => Json::number(self::double($input->text('bits'))),
                'quoted' => Json::quoted($input->text('quote')),
                'compact' => self::written($input->any('value'))->compact(),
                'indented' => self::written($input->any('value'))
                    ->indented(self::indent($input), self::lineEnd($input)),
                'pointer' => self::pointer($case, $input),
                'where' => self::where($input),
                'duration' => Json::parse($input->text('text'), self::limits($input))
                    ->root()
                    ->nanoseconds(TimeUnit::from($input->text('unit'))),
                'itemised' => self::itemised($input),
                'rpc' => self::rpc($case, $input),
                'canonical' => Json::parse($input->text('text'), self::limits($input))
                    ->canonical(Integers::from($input->maybe('integers') ?? 'exact')),
                default => throw new RuntimeException("no kind of case {$case}"),
            }];
        } catch (JsonError $refused) {
            return ['error' => $refused->kind()];
        }
    }

    /** @return array{outer: string, items: list<string|array{error: string, at: int}>} */
    private static function itemised(Input $input): array
    {
        $encoded = $input->maybe('base64');
        $bytes = $encoded === null ? $input->text('text') : base64_decode($encoded, true);
        if ($bytes === false) {
            throw new RuntimeException('the vector holds no base64');
        }
        $read = Json::itemised(
            $bytes,
            array_map(
                static fn(mixed $step): ?string => $step === null || \is_string($step)
                    ? $step
                    : throw new RuntimeException('a step of a way is a name or null'),
                $input->list('way'),
            ),
            $input->texts('beside'),
            self::limits($input),
        );
        $items = [];
        for ($place = 0; $place < $read->count(); ++$place) {
            try {
                $items[] = $read->item($place)->text();
            } catch (JsonError $refused) {
                $items[] = ['error' => $refused->kind(), 'at' => $refused->at];
            }
        }

        return ['outer' => $read->outer()->text(), 'items' => $items];
    }

    /** The double whose 64 bits of IEEE 754 `bits` writes as sixteen hexadecimal digits. */
    private static function double(string $bits): float
    {
        $bytes = hex2bin($bits);
        $read = $bytes === false ? false : unpack('E', $bytes);

        return \is_array($read) && \is_float($read[1])
            ? $read[1]
            : throw new RuntimeException("{$bits} is no double");
    }

    /** The limits of the vector, or the reader's own where it sets none. */
    private static function limits(Input $input): Limits
    {
        if (!$input->has('limits')) {
            return new Limits();
        }
        $set = $input->object('limits');

        return new Limits()->bytes($set->number('bytes'))->depth($set->number('depth'));
    }

    /** The indent the vector names: a number of spaces, `'tab'`, or two spaces where it names none. */
    private static function indent(Input $input): int|string
    {
        $indent = $input->any('indent') ?? 2;

        return \is_int($indent) || \is_string($indent) ? $indent : throw new RuntimeException('an indent');
    }

    private static function lineEnd(Input $input): LineEnd
    {
        return LineEnd::from($input->maybe('line_end') ?? 'lf');
    }

    /** The layout of what is added, as the vector names it. */
    private static function layout(Input $input): Layout
    {
        return new Layout(self::indent($input), self::lineEnd($input));
    }

    /** The vector's text, read each key once where it asks so. */
    private static function document(Input $input): Document
    {
        $unique = $input->any('unique') ?? false;
        if (!\is_bool($unique)) {
            throw new RuntimeException('unique is a flag');
        }
        $text = $input->text('text');
        $limits = self::limits($input);

        return $unique ? Json::parseUnique($text, $limits) : Json::parse($text, $limits);
    }

    /** @return array{values: list<array<string, mixed>>, duplicates: mixed} */
    private static function read(Document $document): array
    {
        return [
            'values' => array_map(static function (Node $node): array {
                $shown = ['path' => $node->path(), 'kind' => $node->kind, 'span' => $node->span];
                $key = $node->key();
                if ($key !== null) {
                    $shown['key'] = ['span' => $key->span, 'name' => $key->name()];
                }
                $said = $node->said();
                if ($said !== null) {
                    $shown['value'] = $said;
                }
                if ($node->shadowed) {
                    $shown['shadowed'] = true;
                }

                return $shown;
            }, $document->values()),
            'duplicates' => $document->duplicates,
        ];
    }

    /**
     * Where the vector's text is refused, or `null` where it is read: its bytes as one object where
     * it asks so.
     */
    private static function where(Input $input): mixed
    {
        $object = $input->any('object') ?? false;
        if (!\is_bool($object)) {
            throw new RuntimeException('object is a flag');
        }
        try {
            if ($object) {
                Json::parseObject(self::bytes($input), self::limits($input));
            } else {
                self::document($input);
            }

            return null;
        } catch (JsonError $refused) {
            return ['error' => $refused->kind(), 'at' => $refused->at, 'line' => $refused->textLine];
        }
    }

    /** The vector's bytes: its `base64`, for bytes that are no UTF-8, or its `text`. */
    private static function bytes(Input $input): string
    {
        $base64 = $input->maybe('base64');
        if ($base64 === null) {
            return $input->text('text');
        }
        $bytes = base64_decode($base64, true);

        return $bytes === false ? throw new RuntimeException("{$base64} is no base64") : $bytes;
    }

    /**
     * A path, as a vector writes one.
     *
     * @return list<string|int>
     */
    private static function path(Input $edit): array
    {
        return array_map(
            static fn(mixed $step): string|int => \is_string($step) || \is_int($step)
                ? $step
                : throw new RuntimeException('a step is a key or an index'),
            $edit->list('path'),
        );
    }

    /** The edit `edit` asks for, planned on `document`. */
    private static function planned(Input $edit, Document $document): Edits
    {
        // Read before the value is made, as a number JSON does not spell so is refused there.
        $op = $edit->text('op');
        $path = self::path($edit);
        $value = self::written($edit->any('value'));

        return match ($op) {
            'set' => $document->set($path, $value),
            'put' => $document->put($path, $value),
            'insert' => $document->insert($path, $edit->text('key'), $value),
            'insert_at' => $document->insertAt($path, $edit->number('index'), $edit->text('key'), $value),
            'remove' => $document->remove($path),
            'rename' => $document->rename($path, $edit->text('key')),
            default => throw new RuntimeException('no such op'),
        };
    }

    /**
     * The edit `edit` asks for, to be made in a session: every field of it is read now, so that a
     * text the session refuses leaves none of it unread.
     *
     * @return Closure(Session): void
     */
    private static function asked(Input $edit): Closure
    {
        $path = self::path($edit);
        $value = self::written($edit->any('value'));
        $op = $edit->text('op');
        $key = \in_array($op, ['insert', 'insert_at', 'rename'], true) ? $edit->text('key') : '';
        $index = $op === 'insert_at' ? $edit->number('index') : 0;

        return static function (Session $session) use ($op, $path, $value, $key, $index): void {
            switch ($op) {
                case 'set':
                    $session->set($path, $value);
                    break;
                case 'put':
                    $session->put($path, $value);
                    break;
                case 'insert':
                    $session->insert($path, $key, $value);
                    break;
                case 'insert_at':
                    $session->insertAt($path, $index, $key, $value);
                    break;
                case 'remove':
                    $session->remove($path);
                    break;
                case 'rename':
                    $session->rename($path, $key);
                    break;
                default:
                    throw new RuntimeException('no such op');
            }
        };
    }

    /** @return array{edits: list<array{int, int, string}>, text: string} */
    private static function edited(Input $input): array
    {
        $text = $input->text('text');
        $document = Json::parse($text, self::limits($input), self::layout($input));
        $edits = self::planned($input, $document);

        return ['edits' => self::replacements($edits), 'text' => $edits->apply($text)];
    }

    /** @return array{text: string, edits: list<array{int, int, string}>, refused: list<array<string, mixed>>} */
    private static function session(Input $input): array
    {
        $given = $input->text('text');
        $asked = array_map(self::asked(...), $input->objects('edits'));
        $session = new Session($given, self::limits($input), self::layout($input));
        $refused = [];
        foreach ($asked as $place => $made) {
            try {
                $made($session);
            } catch (JsonError $wrong) {
                $refused[] = [
                    'edit' => $place,
                    'error' => $wrong->kind(),
                    'at' => $wrong->at,
                    'line' => $wrong->textLine,
                ];
            }
        }
        $edits = $session->edits();
        if ($edits->apply($given) !== $session->text()) {
            throw new RuntimeException('the changes do not give the text');
        }

        return ['text' => $session->text(), 'edits' => self::replacements($edits), 'refused' => $refused];
    }

    /** @return list<array{int, int, string}> */
    private static function replacements(Edits $edits): array
    {
        return array_map(
            static fn(Replacement $replacement): array => [...$replacement->range, $replacement->text()],
            $edits->replacements(),
        );
    }

    /**
     * A new value, as a vector writes one: JSON, but for a number, `{ "number" }`, an object,
     * `{ "object": [[key, value], …] }`, and a raw value, `{ "raw" }`.
     */
    private static function written(mixed $value): NewValue
    {
        return match (true) {
            $value === null => NewValue::null(),
            \is_bool($value) => NewValue::bool($value),
            \is_string($value) => NewValue::string($value),
            \is_array($value) && array_is_list($value) => NewValue::array(array_map(self::written(...), $value)),
            $value instanceof stdClass && isset($value->number) && \is_string($value->number)
                => NewValue::number($value->number),
            $value instanceof stdClass && isset($value->raw) && \is_string($value->raw) => NewValue::raw($value->raw),
            $value instanceof stdClass && isset($value->object) && \is_array($value->object)
                => NewValue::object(self::members($value->object)),
            default => throw new RuntimeException('no new value'),
        };
    }

    /**
     * @param array<mixed> $members
     * @return list<array{string, NewValue}>
     */
    private static function members(array $members): array
    {
        return array_values(array_map(static function (mixed $member): array {
            if (!\is_array($member) || \count($member) !== 2 || !\is_string($member[0] ?? null)) {
                throw new RuntimeException('a member is [key, value]');
            }

            return [$member[0], self::written($member[1] ?? null)];
        }, $members));
    }

    private static function pointer(string $case, Input $input): mixed
    {
        $written = $input->text('pointer');
        $limits = self::limits($input);
        if (str_starts_with($case, 'pointer/read/')) {
            try {
                $pointer = Pointer::parse($written, $limits);

                return ['tokens' => $pointer->tokens(), 'written' => (string) $pointer];
            } catch (PointerError $refused) {
                return ['kind' => $refused->kind(), 'at' => $refused->at];
            }
        }

        return Json::parse($input->text('text'), $limits)->pointed(Pointer::parse($written))?->span;
    }

    private static function version(mixed $given): RpcVersion
    {
        return \is_string($given) ? RpcVersion::from($given) : throw new RuntimeException('a version');
    }

    /** An id, as a vector writes one: a string, `{ "number" }` or `null`. */
    private static function id(mixed $given): string|JsonNumber|null
    {
        return match (true) {
            $given === null, \is_string($given) => $given,
            $given instanceof stdClass && \is_string($given->number ?? null) => new JsonNumber($given->number),
            default => throw new RuntimeException('no id'),
        };
    }

    /** An id, as a vector expects one. */
    private static function idShown(mixed $id): mixed
    {
        return $id instanceof JsonNumber ? ['number' => $id->written()] : $id;
    }

    private static function rpc(string $case, Input $input): mixed
    {
        if (str_starts_with($case, 'rpc/call/')) {
            $call = $input->object('call');
            $made = new RpcCall(self::version($call->any('version')), $call->text('method'));
            if ($call->has('params')) {
                $params = $call->object('params');
                $made = $params->has('positional')
                    ? $made->withPositional(array_map(self::written(...), $params->list('positional')))
                    : $made->withNamed(self::members($params->list('named')));
            }
            if ($call->has('id')) {
                $made = $made->withId(self::id($call->any('id')));
            }

            return $made->compact();
        }
        if (str_starts_with($case, 'rpc/reply/')) {
            $reply = $input->object('reply');
            $version = self::version($reply->any('version'));
            $id = self::id($reply->any('id'));
            if ($reply->has('result')) {
                return RpcReply::result($version, $id, self::written($reply->any('result')))->compact();
            }
            $error = $reply->object('error');
            $failure = new RpcFailure($error->number('code'), $error->text('message'));
            if ($error->has('data')) {
                $failure = $failure->withData(self::written($error->any('data')));
            }

            return RpcReply::error($version, $id, $failure)->compact();
        }
        $document = Json::parse($input->text('text'));

        return self::batched(
            str_starts_with($case, 'rpc/requests/') ? Rpc::requests($document) : Rpc::answers($document),
        );
    }

    /** @return array<string, mixed> */
    private static function batched(RpcBatched $read): array
    {
        $items = array_map(static function (RpcRequest|RpcAnswer|RpcInvalid $item): array {
            if ($item instanceof RpcInvalid) {
                $shown = ['flaw' => $item->kind(), 'at' => $item->at, 'version' => $item->version->value];
                if ($item->hasId()) {
                    $shown['id'] = self::idShown($item->id());
                }

                return ['invalid' => $shown];
            }
            if ($item instanceof RpcRequest) {
                $shown = [
                    'version' => $item->version->value,
                    'method' => $item->method,
                    'notification' => $item->notification,
                ];
                $params = $item->params();
                if ($params !== null) {
                    $shown['params'] = $params->span;
                }
                if ($item->hasId()) {
                    $shown['id'] = self::idShown($item->id());
                }

                return ['request' => $shown];
            }
            $shown = ['version' => $item->version->value];
            if ($item->hasId()) {
                $shown['id'] = self::idShown($item->id());
            }
            $result = $item->result();
            $fault = $item->fault();
            if ($result !== null) {
                $shown['result'] = $result->span;
            } elseif ($fault !== null) {
                $said = ['span' => $fault->node()->span];
                if ($fault->code() !== null) {
                    $said['code'] = $fault->code();
                }
                if ($fault->message() !== null) {
                    $said['message'] = $fault->message();
                }
                $data = $fault->data();
                if ($data !== null) {
                    $said['data'] = $data->span;
                }
                $shown['fault'] = $said;
            }

            return ['answer' => $shown];
        }, $read->items());

        return $read->isBatch ? ['batch' => $items] : ['one' => $items[0]];
    }
}
