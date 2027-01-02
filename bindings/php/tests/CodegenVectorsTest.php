<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Codegen\Collided;
use Lunarlight\Codegen\Collision;
use Lunarlight\Codegen\File;
use Lunarlight\Codegen\Generator;
use Lunarlight\Codegen\Indent;
use Lunarlight\Codegen\Language;
use Lunarlight\Codegen\Model;
use Lunarlight\Codegen\Place;
use Lunarlight\Codegen\Quote;
use Lunarlight\Codegen\Scope;
use Lunarlight\Codegen\Shown;
use Lunarlight\Codegen\Style;
use Lunarlight\Codegen\Unnamed;
use Lunarlight\Codegen\Writer;
use Lunarlight\Named\Casing;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;
use ParseError;
use RuntimeException;
use ValueError;

/**
 * Every vector under `vectors/codegen/`, answered by the extension's classes as the crate's own
 * runner answers it. A case's kind is the directory its path begins with; the shapes are written at
 * the head of `crates/lunarlight-codegen/tests/vectors.rs`. Only a
 * generator refuses an input, where two names are written alike, a shape would print a secret or no
 * types are written in the language, so every other answer is `ok`.
 *
 * A writer's steps are its calls, chained as a caller chains them. A generator's files are those
 * `Generator::kept()` keeps, each PHP file read back by PHP's own parser and the others by
 * nothing, as PHP has no grammar of theirs; `Generator::files()` writes the same. A model's names
 * are a pair for each, as a name of digits is an integer key in PHP, and what is opened is
 * `Opened`'s own lists, which name each part by its place as the vectors do.
 */
final class CodegenVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'codegen';

    /** The calls a writer's step may be, each with a text but the last three. */
    private const array CALLS = ['line', 'open', 'close', 'doc', 'module_doc', 'comment', 'blank', 'indent', 'dedent'];

    protected function answer(Input $input): array
    {
        $case = (string) $this->dataName();
        if (str_starts_with($case, 'generate/')) {
            return self::generated($input, $case);
        }

        return ['ok' => match (true) {
            str_starts_with($case, 'reserved/') => [
                'words' => self::language($input)->reserved(self::place($input)),
            ],
            str_starts_with($case, 'unreserved/') => self::unreserved($input),
            str_starts_with($case, 'identifier/') => self::identifier($input),
            str_starts_with($case, 'literal/') => self::literal($input),
            str_starts_with($case, 'property/') => [
                'property' => Writer::property($input->text('name'), self::style($input)),
            ],
            str_starts_with($case, 'doc/') => self::documented($input),
            str_starts_with($case, 'scope/') => self::scoped($input),
            str_starts_with($case, 'writer/') => self::written($input),
            str_starts_with($case, 'objects/') => [
                'objects' => self::modelled($input, $case)->objects(self::language($input), $input->text('name')),
            ],
            str_starts_with($case, 'names/') => self::named($input, $case),
            str_starts_with($case, 'opened/') => self::opened($input, $case),
            default => throw new RuntimeException("no kind of case {$case}"),
        }];
    }

    private static function language(Input $input): Language
    {
        return Language::from($input->text('language'));
    }

    private static function place(Input $input): Place
    {
        return Place::from($input->text('place'));
    }

    /** @return array{reserved: bool, name: string} */
    private static function unreserved(Input $input): array
    {
        $language = self::language($input);
        $place = self::place($input);
        $word = $input->text('word');

        return ['reserved' => $language->isReserved($word, $place), 'name' => $language->unreserved($word, $place)];
    }

    /** @return array{name: ?string} */
    private static function identifier(Input $input): array
    {
        $language = self::language($input);
        $casing = Casing::from($input->text('casing'));

        return ['name' => $language->identifier($input->text('text'), $casing, self::place($input))];
    }

    /** @return array{literal: string} */
    private static function literal(Input $input): array
    {
        return ['literal' => self::language($input)->literal($input->text('text'), self::style($input))];
    }

    /** The style `input` asks for, or none where it asks for neither a quote nor ASCII alone. */
    private static function style(Input $input): ?Style
    {
        $quote = $input->maybe('quote');
        $ascii = $input->any('ascii');
        if (!\is_bool($ascii) && $ascii !== null) {
            throw new RuntimeException('`ascii` is not a boolean');
        }
        if ($quote === null && $ascii === null) {
            return null;
        }

        return new Style()->prefer(Quote::from($quote ?? 'double'))->ascii($ascii ?? false);
    }

    /**
     * What a scope answers each of its steps: the name it takes, or why it takes none.
     *
     * @return array{answers: list<array<string, array<string, mixed>>>}
     */
    private static function scoped(Input $input): array
    {
        $language = self::language($input);
        $place = self::place($input);
        $scope = $input->any('folded') === true ? Scope::folded($language, $place) : new Scope($language, $place);
        if ($input->has('keeping')) {
            $scope = $scope->keeping($input->texts('keeping'));
        }
        $scope = $scope->bounded(
            $input->has('names') ? $input->number('names') : Scope::NAMES,
            $input->has('length') ? $input->number('length') : Scope::LENGTH,
        );
        $answers = [];
        foreach ($input->objects('steps') as $step) {
            try {
                $numbered = $step->has('numbered');
                $asked = $step->object($numbered ? 'numbered' : 'reported');
                $casing = Casing::from($asked->text('casing'));
                $named = $numbered
                    ? $scope->numbered($asked->text('name'), $casing, $asked->text('source'))
                    : $scope->reported($asked->text('text'), $casing, $asked->text('source'));
                $answers[] = ['named' => [
                    'name' => $named->name,
                    'wanted' => $named->wanted,
                    'first' => $named->first,
                ]];
            } catch (Unnamed $unnamed) {
                $answers[] = ['unnamed' => [
                    'kind' => $unnamed->kind(),
                    'name' => $unnamed->name,
                    'source' => $unnamed->source,
                    'first' => $unnamed->first,
                    'most' => $unnamed->most,
                    'held' => $unnamed->held,
                ]];
            }
        }

        return ['answers' => $answers];
    }

    /**
     * A text as `inert` or as `span` writes it, whichever the input asks for, and the doc comment its
     * language's writer makes of that.
     *
     * @return array{text: string, doc: string}
     */
    private static function documented(Input $input): array
    {
        $said = $input->has('inert')
            ? Writer::inert($input->text('inert'))
            : Writer::span($input->text('span'));

        return ['text' => $said, 'doc' => new Writer(self::language($input))->doc($said)->text()];
    }

    /** @return array{text: string} */
    private static function written(Input $input): array
    {
        $language = self::language($input);
        $indent = match (true) {
            !$input->has('indent') => null,
            $input->any('indent') === 'tab' => Indent::tab(),
            default => Indent::spaces($input->object('indent')->number('spaces')),
        };
        $writer = new Writer($language, $indent);
        foreach ($input->objects('steps') as $step) {
            $calls = array_values(array_filter(self::CALLS, static fn(string $call): bool => $step->has($call)));
            if (\count($calls) !== 1) {
                throw new RuntimeException('a step is one call');
            }
            $call = $calls[0];
            $text = $step->maybe($call) ?? '';
            $answered = match ($call) {
                'line' => $writer->line($text),
                'open' => $writer->open($text),
                'close' => $writer->close($text),
                'doc' => $writer->doc($text),
                'module_doc' => $writer->moduleDoc($text),
                'comment' => $writer->comment($text),
                'blank' => $writer->blank(),
                'indent' => $writer->indent(),
                default => $writer->dedent(),
            };
            if ($answered !== $writer) {
                throw new RuntimeException("{$call} answers another writer");
            }
        }

        return ['text' => $writer->text()];
    }

    /**
     * The documents of `input`, each its name and its text.
     *
     * @return array<array-key, string>
     */
    private static function documents(Input $input, string $case): array
    {
        $documents = [];
        foreach ($input->list('documents') as $document) {
            if (!\is_array($document) || \count($document) !== 2) {
                throw new RuntimeException("{$case}: a document is a name and its text");
            }
            [$name, $text] = $document;
            if (!\is_string($name) || !\is_string($text) || \array_key_exists($name, $documents)) {
                throw new RuntimeException("{$case}: a document is a name of its own and a text");
            }
            $documents[$name] = $text;
        }

        return $documents;
    }

    /** The model of the schema the documents of `input` hold, read from its entry or the first. */
    private static function modelled(Input $input, string $case): Model
    {
        return new Model(self::documents($input, $case), $input->maybe('entry'), $input->maybe('secret'));
    }

    /**
     * Each type of the model by its name there and the name the language writes it by.
     *
     * @return array{names: list<array{string, string}>}
     */
    private static function named(Input $input, string $case): array
    {
        $names = [];
        foreach (self::modelled($input, $case)->names(self::language($input)) as $name => $written) {
            $names[] = [(string) $name, $written];
        }

        return ['names' => $names];
    }

    /**
     * The place of each part of the model that is opened, and what each opened union tells its
     * values apart by.
     *
     * @return array{open: list<list<string>>, known: list<array{at: list<string>, known: list<string>}>}
     */
    private static function opened(Input $input, string $case): array
    {
        $opened = self::modelled($input, $case)->opened();

        return ['open' => $opened->open(), 'known' => $opened->unions()];
    }

    /**
     * The files kept, or each two names written alike where the generator refuses them.
     *
     * @return array<string, mixed>
     */
    private static function generated(Input $input, string $case): array
    {
        $documents = self::documents($input, $case);
        $entry = $input->maybe('entry');
        $generator = new Generator(self::language($input));
        $root = $input->maybe('root');
        if ($root !== null) {
            $generator = $generator->root($root);
        }
        $namespace = $input->maybe('namespace');
        if ($namespace !== null) {
            $generator = $generator->namespace($namespace);
        }
        if (self::asked($input, 'numbered')) {
            $generator = $generator->numbered();
        }
        if (self::asked($input, 'open')) {
            $generator = $generator->open();
        }
        if (self::asked($input, 'shapes')) {
            $generator = $generator->shapes();
        }
        if (self::asked($input, 'shapes_with_secrets')) {
            $generator = $generator->shapesWithSecrets();
        }
        if (self::asked($input, 'live_markdown')) {
            $generator = $generator->liveMarkdown();
        }
        if (self::asked($input, 'defaults')) {
            $generator = $generator->defaults();
        }
        if (self::asked($input, 'single_option')) {
            $generator = $generator->singleOption();
        }
        if (self::asked($input, 'fields_in_place')) {
            $generator = $generator->fieldsInPlace();
        }
        $secret = $input->maybe('secret');
        try {
            $kept = $generator->kept($documents, self::grammar($generator->language), $entry, $secret);
        } catch (Shown $shown) {
            return ['error' => $shown->kind()];
        } catch (ValueError $unwritten) {
            if ($unwritten->getMessage() !== "no types are written in {$generator->language->value}") {
                throw $unwritten;
            }

            return ['error' => 'unwritten'];
        } catch (Collided $collided) {
            if ($input->any('collisions') !== true) {
                return ['error' => $collided->kind()];
            }
            $collisions = array_map(static fn(Collision $collision): array => [
                'name' => $collision->name,
                'within' => $collision->within,
                'first' => $collision->first,
                'second' => $collision->second,
            ], $collided->collisions());

            return ['ok' => ['collisions' => $collisions]];
        }
        $files = array_map(
            static fn(File $file): array => ['path' => $file->path, 'text' => $file->text()],
            $kept,
        );
        $written = array_map(
            static fn(File $file): array => ['path' => $file->path, 'text' => $file->text()],
            $generator->files($documents, $entry, $secret),
        );
        if ($written !== $files) {
            throw new RuntimeException("{$case}: files() writes other files than kept() keeps");
        }

        return ['ok' => ['files' => $files]];
    }

    /**
     * The grammar a file of `language` is read back by: PHP's own parser for PHP, and none for the
     * others.
     *
     * @return callable(File): ?string
     */
    private static function grammar(Language $language): callable
    {
        if ($language !== Language::Php) {
            return static fn(File $file): ?string => null;
        }

        return static function (File $file): ?string {
            try {
                token_get_all($file->text(), TOKEN_PARSE);
            } catch (ParseError $error) {
                return $error->getMessage();
            }

            return null;
        };
    }

    /** Whether `input` asks for `name`, which it does not where it leaves it out. */
    private static function asked(Input $input, string $name): bool
    {
        $asked = $input->any($name) ?? false;
        if (!\is_bool($asked)) {
            throw new RuntimeException("`{$name}` is not a boolean");
        }
        return $asked;
    }
}
