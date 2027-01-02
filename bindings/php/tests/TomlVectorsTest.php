<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Tests\Support\Files;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;
use Lunarlight\Toml\Limits;
use Lunarlight\Toml\Toml;
use Lunarlight\Toml\TomlError;
use Lunarlight\Toml\Value;
use Lunarlight\Toml\ValueKind;
use Override;
use PHPUnit\Framework\Attributes\DataProvider;
use RuntimeException;
use stdClass;

/**
 * Every vector of `vectors/toml/`, answered by the extension's classes as the crate's own runner
 * answers it. The shapes are written at the head of `crates/lunarlight-toml/tests/vectors.rs`: a
 * case's directories say what it asks, and a refusal is answered as its kind, its byte and its
 * line, and for a case of `where/` its column and the key path of its setting too.
 *
 * @phpstan-type Asked array{
 *     text: string,
 *     bytes: ?int,
 *     lines: ?int,
 *     key: ?string,
 *     path: list<string>,
 *     index: ?int,
 *     typed: mixed,
 *     lists: int,
 *     start: ?int,
 *     end: ?int,
 *     message: ?string,
 *     from: ?string,
 *     from_path: list<string>,
 *     comment: ?string,
 * }
 */
final class TomlVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'toml';

    /** The directories of the vector being answered, from `vectors/toml/`. */
    private string $case = '';

    #[Override]
    #[DataProvider('vectors')]
    public function testTheVectorIsAnswered(string $path): void
    {
        $this->case = substr($path, \strlen(Files::repository('vectors/' . self::COMPONENT)) + 1);
        parent::testTheVectorIsAnswered($path);
    }

    protected function answer(Input $input): array
    {
        $asked = self::asked($input);
        $where = str_starts_with($this->case, 'where/');
        $how = explode('/', $where ? substr($this->case, \strlen('where/')) : $this->case)[0];
        try {
            $answer = self::asking($how, $asked);
        } catch (TomlError $refused) {
            if (!$where) {
                return self::refusedAt($refused->kind(), $refused->at, $refused->fileLine);
            }
            $fields = [
                'error' => $refused->kind(),
                'at' => $refused->at,
                'line' => $refused->fileLine,
                'column' => $refused->column,
                'path' => $refused->path(),
            ];

            return ['ok' => $refused->fix === null ? $fields : $fields + ['fix' => $refused->fix]];
        }
        if ($where) {
            throw new RuntimeException("{$this->case} asks for a refusal, and was answered");
        }

        return ['ok' => $answer];
    }

    /**
     * Every field a case may hand over, each read before anything is asked, as a refusal ends the
     * case.
     *
     * @return Asked
     */
    private static function asked(Input $input): array
    {
        $limits = $input->object('limits');
        $span = $input->any('span');

        return [
            'text' => $input->maybe('text') ?? '',
            'bytes' => $limits->has('bytes') ? $limits->number('bytes') : null,
            'lines' => $limits->has('lines') ? $limits->number('lines') : null,
            'key' => $input->maybe('key'),
            'path' => $input->texts('path'),
            'index' => $input->has('index') ? $input->number('index') : null,
            'typed' => $input->any('typed'),
            'lists' => $input->has('lists') ? $input->number('lists') : 0,
            'start' => $span instanceof stdClass && \is_int($span->start ?? null) ? $span->start : null,
            'end' => $span instanceof stdClass && \is_int($span->end ?? null) ? $span->end : null,
            'message' => $input->maybe('message'),
            'from' => $input->maybe('from'),
            'from_path' => $input->texts('from_path'),
            'comment' => $input->maybe('comment'),
        ];
    }

    /** @param Asked $asked */
    private static function limits(array $asked): Limits
    {
        $limits = new Limits();
        $limits = \is_int($asked['bytes']) ? $limits->bytes($asked['bytes']) : $limits;

        return \is_int($asked['lines']) ? $limits->lines($asked['lines']) : $limits;
    }

    /**
     * What `how`, the directory that names what a case asks, answers.
     *
     * @param Asked $asked
     */
    private static function asking(string $how, array $asked): mixed
    {
        [$text, $path] = [$asked['text'], $asked['path']];
        switch ($how) {
            case 'quoted':
                return Toml::quoted($text);
            case 'bare':
                $bare = Toml::bare($text);

                return $bare === null ? null : self::written($bare);
            case 'spelt':
                return Toml::spelt($text)?->value;
            case 'refused':
                throw TomlError::refused($text, (string) $asked['message'], $asked['start'], $asked['end']);
            case 'setting':
                throw TomlError::setting($text, $path);
        }
        $file = Toml::read($text, self::limits($asked));
        switch ($how) {
            case 'read':
                return ['settings' => array_map(
                    static fn(array $setting): array => [
                        'path' => $setting[0],
                        'value' => $setting[1] instanceof Value ? self::written($setting[1]) : null,
                    ],
                    $file->settings(),
                )];
            case 'get':
                $value = $file->get($path);

                return $value === null ? null : self::written($value);
            case 'keys':
                return $file->keys($path);
            case 'len':
                return $file->len($path);
            case 'span':
                return $file->span($path);
            case 'sectioned':
                return $file->sectioned($path);
            case 'spelling':
                $file->spelling();

                return true;
            case 'remove':
                $file->remove($path);
                break;
            case 'rename':
                $file->rename($path, (string) $asked['key']);
                break;
            case 'clear':
                $file->clear($path);
                break;
            case 'comment':
                $file->comment($path, (string) $asked['comment']);
                break;
            case 'splice':
                $file->splice($path, Toml::read((string) $asked['from']), $asked['from_path']);
                break;
            default:
                self::changed($file, $how, $asked);
        }

        return $file->text();
    }

    /**
     * `file` with the value a case writes set, put, pushed or inserted, as `how` says.
     *
     * @param Asked $asked
     */
    private static function changed(Toml $file, string $how, array $asked): void
    {
        $path = $asked['path'];
        $value = self::typed($asked['typed']);
        for ($lists = $asked['lists']; $lists > 0; $lists--) {
            $value = Value::list([$value]);
        }
        match ($how) {
            'set' => $file->set($path, $value),
            'put' => $file->put($path, $value),
            'push' => $file->push($path, $value),
            'insert' => $file->insert($path, (string) $asked['key'], $value),
            'insert_at' => $file->insertAt($path, (int) $asked['index'], (string) $asked['key'], $value),
            default => throw new RuntimeException("no kind of case {$how}"),
        };
    }

    /** @return array<string, mixed> `value` as a vector writes a TOML value */
    private static function written(Value $value): array
    {
        return match ($value->kind) {
            ValueKind::Text => ['text' => $value->said()],
            ValueKind::Integer => ['integer' => self::integer((int) $value->number())],
            ValueKind::Bool => ['bool' => $value->flag()],
            ValueKind::List => ['list' => array_map(self::written(...), $value->items())],
            ValueKind::Table => ['table' => self::entries($value)],
            ValueKind::Inline => ['inline' => self::entries($value)],
        };
    }

    /** An integer a JSON reader holds exactly, from -(2^53 - 1) to 2^53 - 1, or its decimal text. */
    private static function integer(int $number): int|string
    {
        return $number > -(1 << 53) && $number < 1 << 53 ? $number : (string) $number;
    }

    /** @return list<array{key: string, value: array<string, mixed>}> */
    private static function entries(Value $table): array
    {
        return array_map(
            static fn(array $entry): array => ['key' => $entry[0], 'value' => self::written($entry[1])],
            $table->entries(),
        );
    }

    /** The TOML value a vector writes, an object of one key. */
    private static function typed(mixed $json): Value
    {
        if (!$json instanceof stdClass) {
            throw new RuntimeException('a value is an object of one key');
        }
        $kind = (string) array_key_first((array) $json);
        $held = $json->{$kind};

        return match ($kind) {
            'text' => Value::text(\is_string($held) ? $held : throw new RuntimeException('a text is a string')),
            'integer' => Value::integer(self::whole($held)),
            'bool' => Value::bool((bool) $held),
            'list' => Value::list(array_map(self::typed(...), array_values((array) $held))),
            'table' => Value::table(self::members($held)),
            'inline' => Value::inline(self::members($held)),
            default => throw new RuntimeException("no TOML value {$kind}"),
        };
    }

    /** An integer a vector writes: a number, or the decimal text of one a JSON reader does not hold exactly. */
    private static function whole(mixed $held): int
    {
        if (\is_int($held)) {
            return $held;
        }
        $read = \is_string($held) ? filter_var($held, FILTER_VALIDATE_INT) : false;

        return \is_int($read) ? $read : throw new RuntimeException('an integer is a number or its decimal text');
    }

    /** @return list<array{string, Value}> the entries of a table a vector writes */
    private static function members(mixed $held): array
    {
        return array_map(
            static fn(mixed $entry): array => $entry instanceof stdClass && \is_string($entry->key)
                ? [$entry->key, self::typed($entry->value)]
                : throw new RuntimeException('an entry is an object of a key and a value'),
            array_values((array) $held),
        );
    }
}
