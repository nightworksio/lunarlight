<?php

// The classes ext-lunarlight registers for `codegen`, as PHP declares them, for an analysis and
// for an editor, under `Lunarlight\Codegen\`. A plain value is a `readonly` property, which the
// extension serves by a getter. It is never loaded: the extension defines these classes. The
// extension's `tests/StubTest.php` holds each class, property and method here to the extension's
// own.

declare(strict_types=1);

namespace Lunarlight\Codegen {
    use Lunarlight\Named\Casing;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use RuntimeException;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /**
     * A language code is generated in, by the name every language gives it. TypeScript stands for
     * JavaScript too: every name and literal written for it reads the same in JavaScript.
     */
    enum Language: string
    {
        /** Rust, edition 2024. */
        case Rust = 'rust';

        /** TypeScript, and JavaScript as ECMAScript 2025 writes it, in a module. */
        case TypeScript = 'typescript';

        /** PHP 8.4 and 8.5. */
        case Php = 'php';

        /** Python 3. */
        case Python = 'python';

        /** Go 1. */
        case Go = 'go';

        /** Java, and so the JVM. */
        case Java = 'java';

        /** Swift 6. */
        case Swift = 'swift';

        /**
         * How a level of the language's code is indented where nothing else is asked for: four spaces
         * in Rust, PHP, Python, Java and Swift, two in TypeScript, as Prettier writes it, and a tab in
         * Go, as gofmt does.
         */
        public function indent(): Indent
        {
        }

        /**
         * Every word a name in `place` cannot be, each list written out from the source it cites, in
         * the order of their bytes.
         *
         * @return list<string>
         */
        public function reserved(Place $place): array
        {
        }

        /** Whether a name in `place` cannot be `word`. PHP's words are read in any case. */
        public function isReserved(string $word, Place $place): bool
        {
        }

        /**
         * `word` as a name in `place`, kept clear of the words reserved there: a raw identifier in
         * Rust where one can be, and `_` after it elsewhere.
         */
        public function unreserved(string $word, Place $place): string
        {
        }

        /**
         * The name `text` gives in `casing` in `place`: cased, with `_` before a leading digit, and
         * kept clear of the words reserved there; or null where it holds no word, or `casing` is
         * kebab case, which no language takes as a name.
         */
        public function identifier(#[SensitiveParameter] string $text, Casing $casing, Place $place): ?string
        {
        }

        /**
         * `text` as a string literal of the language, quotes included, which the language reads back
         * as exactly `text`: the quote and the backslash escaped, `$` in PHP's double quotes, and every
         * control character, every character that shows as nothing and every space that is not U+0020
         * as the language's escape, in `style`, or the default one where it is left out.
         */
        public function literal(#[SensitiveParameter] string $text, ?Style $style = null): string
        {
        }
    }

    /** Where a name stands, which decides the words it cannot be, by the name every language gives it. */
    enum Place: string
    {
        /** The name of a type: a struct, a class, an interface, an enum. */
        case Type = 'type';

        /** The name of a function or a method. */
        case Function = 'function';

        /** The name of a variable or a parameter. */
        case Variable = 'variable';

        /** The name of a field or a property, written after a `.` or `->`. */
        case Member = 'member';
    }

    /** A quote a string literal may be written in. */
    enum Quote: string
    {
        /** `'`. */
        case Single = 'single';

        /** `"`, which every language here has. */
        case Double = 'double';
    }

    /**
     * How a literal is written where the language leaves a choice: by default in double quotes, with
     * every character that needs no escape written as itself, as Prettier, Black and rustfmt leave a
     * literal. Each change answers a new style.
     */
    final class Style
    {
        /** The quote written where the text gives no reason for the other. */
        public readonly Quote $quote;

        /** Whether every character beyond ASCII is written as an escape. */
        public readonly bool $ascii;

        /** The style where nothing else is asked for. */
        public function __construct()
        {
        }

        /** This style, preferring `quote`. Rust has one quote for a string, and writes it whatever is preferred. */
        public function prefer(Quote $quote): self
        {
        }

        /** This style, writing every character beyond ASCII as an escape where `ascii` is true. */
        public function ascii(bool $ascii): self
        {
        }
    }

    /**
     * What one level of indentation is: a number of spaces, from 0 to 255, or one tab. Only
     * {@see Indent::spaces()}, {@see Indent::tab()} and {@see Language::indent()} make one.
     */
    final class Indent
    {
        /** How many spaces a level is, or null where it is a tab. */
        public readonly ?int $spaces;

        private function __construct()
        {
        }

        /**
         * A level of `spaces` spaces.
         *
         * @throws ValueError where `spaces` is not from 0 to 255
         */
        public static function spaces(int $spaces): self
        {
        }

        /** A level of one tab. */
        public static function tab(): self
        {
        }
    }

    /**
     * A file of one language written a line at a time, each at the depth it is opened to. The code on
     * each line is the caller's, and is written as it is given; a line ends with `\n` alone, and a
     * line with nothing on it has no indentation either.
     *
     * A doc comment or a comment holds text from anywhere, and nothing in it can end the comment early
     * or hide in it: `*\/` in a block, `?>` in a PHP comment, a line separator, or a coding
     * declaration in Python's first two lines. Each call that writes or indents answers the writer
     * itself, so calls chain. What reads a doc comment besides the language, Markdown, a tag or a test
     * runner, takes a text as plain text where it is written by {@see Writer::inert()} first.
     */
    final class Writer
    {
        /** A writer of `language`, indenting each level by `indent`, or as {@see Language::indent()} says. */
        public function __construct(Language $language, ?Indent $indent = null)
        {
        }

        /** Writes `code`, each of its lines at the current depth. */
        public function line(#[SensitiveParameter] string $code): static
        {
        }

        /** Writes a line with nothing on it. */
        public function blank(): static
        {
        }

        /** Writes `code`, such as `fn main() {`, and indents what follows one level deeper. */
        public function open(#[SensitiveParameter] string $code): static
        {
        }

        /** Indents what follows one level less, and writes `code`, such as `}`. */
        public function close(#[SensitiveParameter] string $code): static
        {
        }

        /** Indents what follows one level deeper. */
        public function indent(): static
        {
        }

        /** Indents what follows one level less, and no less than not at all. */
        public function dedent(): static
        {
        }

        /** Writes `text` as the doc comment of what follows, or in Python, of what it follows. */
        public function doc(#[SensitiveParameter] string $text): static
        {
        }

        /**
         * Writes `text` as the doc comment of the module or file it is in: in Rust after `//!`, and in
         * the other languages as {@see Writer::doc()} writes it.
         */
        public function moduleDoc(#[SensitiveParameter] string $text): static
        {
        }

        /** Writes `text` as a comment, a line of comment for each of its lines. */
        public function comment(#[SensitiveParameter] string $text): static
        {
        }

        /**
         * `text` written so that whatever reads a doc comment takes it for plain text, a line for each
         * of its lines, to be handed to {@see Writer::doc()}. A line loses the spaces and tabs around
         * it; `` \ ` * _ [ ] | ~ @ `` are each written after a backslash, and `&`, `<` and `>` as the
         * entity that names each; a `#`, `+`, `-`, `=`, `:` or `.` that starts a line, the `.` or `)`
         * after the digits that start one, the `:` before a `/` and the `.` after `www` are written
         * after a backslash too. So rustdoc and `doctest` run no block of it, no tag of PHPDoc, JSDoc or
         * TSDoc is read in it, and it shows no link and no HTML.
         */
        public static function inert(#[SensitiveParameter] string $text): string
        {
        }

        /**
         * `text` as Markdown's inline code, which nothing in it ends: between runs of backticks one
         * longer than the longest it holds, on one line, with a space inside each run where it starts
         * or ends with a backtick or a space. Nothing in it is escaped, so a reader that knows no
         * Markdown is handed {@see Writer::inert()} text instead.
         */
        public static function span(#[SensitiveParameter] string $text): string
        {
        }

        /**
         * `name` as the name of a property of TypeScript or JavaScript, in an object, an interface, a
         * type or a class: bare where it is ASCII letters, digits, `_` and `$` that no digit starts,
         * which a word the language keeps is too, and otherwise a string literal in `style`. A name of
         * digits is quoted, since bare it is a number, and `__proto__`, `constructor` and `prototype`
         * are each a computed name, `["__proto__"]`, where ECMAScript gives them no meaning of their own.
         */
        public static function property(string $name, ?Style $style = null): string
        {
        }

        /** How many levels the next line is indented. */
        public function depth(): int
        {
        }

        /** What has been written. */
        public function text(): string
        {
        }
    }

    /**
     * A file a {@see Generator} writes: where it goes, under the directory of the types, with `/`
     * between its parts, and what it says. Only the extension makes one.
     */
    final class File
    {
        /** Where it goes, under the directory of the types. */
        public readonly string $path;

        private function __construct()
        {
        }

        /** What it says. */
        public function text(): string
        {
        }
    }

    /**
     * A file a {@see Generator} wrote that its language's grammar did not read back, and what the
     * grammar said of it: a fault of the generator, never of the schema, so no file was kept. Only the
     * extension makes one. Where the extension carries `problem`, it explains itself as the problem
     * its reader sees.
     */
    final class Unread extends RuntimeException implements Explain, Refusal
    {
        /** The file's path. */
        public readonly string $path;

        private function __construct()
        {
        }

        /** What the grammar said of it. */
        public function reason(): string
        {
        }

        /** Its kind, `unread`: the same in every language whatever the grammar said. */
        public function kind(): string
        {
        }

        /**
         * This refusal, explained as the problem `code`: what happened, what it means and what to do,
         * with its message as the detail.
         */
        public function explain(Code $code): Problem
        {
        }

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
        {
        }
    }

    /**
     * Two names a {@see Generator}'s language writes alike, so that the second has none of its own:
     * `pet-owner` and `petOwner` are both `PetOwner` as a type. Each is said as the schema writes it,
     * and a type written in place, which has no name there, by where it is: `Pet owner`.
     */
    final class Collision
    {
        /** The name both are written by. */
        public readonly string $name;

        /**
         * The type both are in, by the name it is written by, where they are two of its fields or of
         * its values, and null where they are types.
         */
        public readonly ?string $within;

        /** The one that has the name, and null where the generator keeps it for a file of its own. */
        public readonly ?string $first;

        /** The one that has none. */
        public readonly string $second;

        private function __construct()
        {
        }
    }

    /**
     * Every name of a schema that a {@see Generator}'s language writes as it writes another, for which
     * it writes no file unless it is told to number them.
     */
    final class Collided extends RuntimeException implements Explain, Refusal
    {
        private function __construct()
        {
        }

        /**
         * Each two names written alike, in the order they are found: the schema's own types, then what
         * each holds.
         *
         * @return non-empty-list<Collision>
         */
        public function collisions(): array
        {
        }

        /** Its kind, `collided`: the same in every language. */
        public function kind(): string
        {
        }

        /**
         * This refusal, explained as the problem `code`: what happened, what it means and what to do,
         * with its message as the detail.
         */
        public function explain(Code $code): Problem
        {
        }

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
        {
        }
    }

    /**
     * The types of a schema that hold a secret, where a {@see Generator} is asked for shapes: an array
     * and a dict print whole whatever holds them, so it writes no file.
     */
    final class Shown extends RuntimeException implements Explain, Refusal
    {
        private function __construct()
        {
        }

        /**
         * The name of each type that holds a secret, as the language writes it.
         *
         * @return non-empty-list<string>
         */
        public function types(): array
        {
        }

        /** Its kind, `shown`: the same in every language. */
        public function kind(): string
        {
        }

        /**
         * This refusal, explained as the problem `code`: what happened, what it means and what to do,
         * with its message as the detail.
         */
        public function explain(Code $code): Problem
        {
        }

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
        {
        }
    }

    /**
     * Writes the types of a JSON Schema in one language, a file for each type, as a client reads and
     * writes the JSON the schema checks: serde's structs and enums in Rust, interfaces in TypeScript,
     * final readonly classes with phpstan's types in PHP, and dataclasses in Python. A field that may
     * be left out is told apart from one that may be null in each. Each change answers a new
     * generator.
     */
    final class Generator
    {
        /** The language it writes. */
        public readonly Language $language;

        /**
         * A generator of `language`, which names the document's type `Root` and writes PHP in `Types`.
         * Types are written in Rust, TypeScript, PHP and Python; of any other, {@see files()} throws.
         */
        public function __construct(Language $language)
        {
        }

        /**
         * Each `format` that names how wide a whole number is, with the Rust type a number of it is
         * held in, as a pair: `int` and `uint` alone are a machine's own, held in 64 bits. A generator
         * reads a width from these, and whoever holds a schema to the formats a client is written from
         * reads the names from them.
         *
         * @return list<array{string, string}>
         */
        public static function widths(): array
        {
        }

        /** This generator, naming the document's type after `name` where the schema names it nothing. */
        public function root(string $name): self
        {
        }

        /**
         * This generator, writing PHP in `namespace`: its segments, parted by `\`, each cased as a
         * class's name is. A namespace with no segment of words is `Types`.
         */
        public function namespace(string $namespace): self
        {
        }

        /**
         * This generator, numbering a name its language writes as it writes another, rather than
         * refusing the schema: the first number from 2 that frees it. Which of two has the number can
         * change as the schema gains a third, so this is for a schema a caller reads and cannot change.
         */
        public function numbered(): self
        {
        }

        /**
         * This generator, writing types that hold what a later version of the schema may say, for a
         * client of a service that is released apart from it. In PHP a closed set of strings holds any
         * other string beside its enum (`Colour|string`), and a tagged union a value of any other tag,
         * whole, in a class of its own (`ShapeUnrecognised`), as does an untagged union whose every
         * option has a key of its own: a string of a closed set, or the one member of an object. Any
         * other untagged union is as it is, and so is what its options hold where two of them are one
         * kind of JSON value: it is read by the first that takes a value.
         */
        public function open(): self
        {
        }

        /**
         * This generator, writing PHP as phpstan's types of the arrays `json_decode` makes of the JSON,
         * for a client that hands those on and builds no object of them: one file, `Shapes.php`, whose
         * interface carries a `@phpstan-type` for each type, for a class to take with
         * `@phpstan-import-type`. An object is `array{…}` by the names the JSON has, without what the
         * schema allows and does not name, a closed set of strings is a union of them, and a number is
         * `float|int`. What an open type holds beside what it names is `_Unrecognised`, a string no
         * value is, and types that name one another in a circle are `mixed` where it closes.
         *
         * Python is written as a `TypedDict` for each object, as `json.loads` makes its dict. The other
         * languages write what they do without it. A schema that holds a secret is refused as
         * {@see Shown}, unless {@see shapesWithSecrets()} asks for it in Python.
         */
        public function shapes(): self
        {
        }

        /**
         * This generator, writing {@see shapes()}, in Python also of a schema that holds a secret. A dict
         * prints whole, so each such type says so in its doc, with the fields to leave out. Beside them
         * `_HIDDEN` has the paths of the secrets in each type, at any depth, by the type's name, a union's
         * and each of its variants', and `_redacted(name, value)` is a copy of a value to print, with
         * `[REDACTED]` in place of each secret, and `_hiding(name, value)` the value in a dict that prints
         * as that copy does. Both hide a marked member by its name too, wherever it turns up. PHP's
         * shapes have no such copy, and are refused all the same.
         */
        public function shapesWithSecrets(): self
        {
        }

        /**
         * This generator, writing a field that may be left out as what its schema's `default` says where
         * it is, rather than as left out: the constructor's default in PHP, where a list and a map are
         * `[]` and a string of a closed set is its enum's case. Whoever reads the value cannot tell one
         * left out from one that says its default. A `default` the field's type does not hold is passed
         * over, and so is a list or an object of something, and one of a union, of any value or of a
         * secret.
         */
        public function defaults(): self
        {
        }

        /**
         * This generator, writing Rust with one `Option` for a field that may be left out or null, which
         * are then read alike. The other languages write what they do without it.
         */
        public function singleOption(): self
        {
        }

        /**
         * This generator, writing Rust with the fields of a tagged union's variant in the variant, rather
         * than in a struct of its own, but of an open union. The other languages write what they do
         * without it.
         */
        public function fieldsInPlace(): self
        {
        }

        /**
         * This generator, writing each description as its schema has it, for a caller who vouches
         * for the schema: its Markdown is read as Markdown, and is not written through
         * {@see Writer::inert()}. What that gives up is what `inert()` holds off, but for a test of
         * the crate the types are in. A fenced block of a description, and one indented by four
         * spaces, is a block of code, but in Rust: rustdoc runs one as a test, so there the marks of
         * a fence are written as text and the indentation is cut short, and `cargo test` finds none.
         * In Python a line after `>>>` is one `doctest` runs; a line that starts with `@` is a tag
         * to PHPDoc, JSDoc and TSDoc; a link is shown as a link, and HTML as HTML. So a schema from
         * anywhere is never written so.
         *
         * The comment itself stays the generator's: a `*\/`, a `"""`, a character that ends a line, a
         * control character and one that changes the direction of text are written as
         * {@see Writer::doc()} writes them, and no description ends its comment or hides what follows
         * it.
         */
        public function liveMarkdown(): self
        {
        }

        /**
         * The files of the types of the schema `documents` hold, each its name and its text, read from
         * the one `entry` names, or from the first, in the order of their paths. A name PHP keeps as
         * an integer key is read as its digits.
         *
         * `secret` names a keyword of the caller's that marks a secret, such as `x-secret`. What it marks
         * is in no printed form of a type: in PHP a parameter is kept out of a trace, and `var_dump` and
         * `print_r` show `[REDACTED]`. `var_export`, `json_encode` and a cast to an array go over
         * every property by itself, and show it.
         *
         * @param array<array-key, string> $documents
         * @return list<File>
         * @throws Collided where two names are written alike and this generator does not number them
         * @throws Shown where it writes shapes and the schema holds a secret
         * @throws ValueError where no types are written in the language, the documents are not a
         *                    schema, or a text is not UTF-8
         * @throws TypeError where a document's text is no string
         */
        public function files(
            #[SensitiveParameter]
            array $documents,
            ?string $entry = null,
            ?string $secret = null,
        ): array {
        }

        /**
         * The files of {@see Generator::files()}, each read back by `grammar`, the language's own,
         * before any is kept: it is handed each file, and answers null where it reads it, or what it
         * says of one it does not.
         *
         * @param array<array-key, string> $documents
         * @param callable(File): ?string $grammar
         * @return list<File>
         * @throws Collided where two names are written alike and this generator does not number them
         * @throws Shown where it writes shapes and the schema holds a secret
         * @throws Unread for the first file `grammar` does not read
         * @throws ValueError where no types are written in the language, the documents are not a
         *                    schema, or a text is not UTF-8
         * @throws TypeError where a document's text is no string, `grammar` is no callable, or it
         *                   answers neither null nor a string
         */
        public function kept(
            #[SensitiveParameter]
            array $documents,
            callable $grammar,
            ?string $entry = null,
            ?string $secret = null,
        ): array {
        }
    }

    /**
     * The types of a JSON Schema, read once from its documents, for what writes a client beside a
     * {@see Generator}: the name each is written by in a language, and the objects a value of one may
     * be.
     */
    final class Model
    {
        /**
         * The types of the schema `documents` hold, each its name and its text, read from the one
         * `entry` names, or from the first. A name PHP keeps as an integer key is read as its digits.
         * `secret` names a keyword of the caller's that marks a secret.
         *
         * @param array<array-key, string> $documents
         * @throws ValueError where the documents are not a schema, or a text is not UTF-8
         * @throws TypeError where a document's text is no string
         */
        public function __construct(
            #[SensitiveParameter]
            array $documents,
            ?string $entry = null,
            ?string $secret = null,
        ) {
        }

        /**
         * The name `language` writes each object a value of the type `name` is one of by, each once: a
         * struct or a tagged union, and of a union, each of its options, a type named so or an object
         * written in place that its one member names (`AnswerIndexerProtocol`). A client's function
         * that takes or answers such a value names each class. Null where a value of it may be
         * something else, or the model has no type of that name.
         *
         * @return ?list<string>
         */
        public function objects(Language $language, string $name): ?array
        {
        }

        /**
         * The name `language` writes each of the model's types by, under its name in the model, in
         * the order of those names' bytes: as it is where every language writes a type by it, and
         * otherwise made of its words (`body-setup` is `BodySetup`), with a number after it where
         * another type has it. A name of digits is a key PHP keeps as an integer.
         *
         * @return array<array-key, string>
         */
        public function names(Language $language): array
        {
        }

        /** Which of its parts a {@see Generator} asked for open types opens, the same in every language. */
        public function opened(): Opened
        {
        }
    }

    /**
     * Which parts of a {@see Model} a {@see Generator} asked for open types opens, for what reads a
     * value by the model rather than by the types, as a client in TypeScript does. Only the extension
     * makes one.
     *
     * Each part is named by its place, a list of texts: `["type", name]` for a named type and
     * `["entry"]` for the document's own, then, part by part, `"field"` and its name, `"rest"` for
     * the type of the members beside a struct's fields, `"variant"` and its tag's value, `"option"`
     * and its place from 0, `"item"` for a list's, `"element"` and its place from 0 for a tuple's,
     * `"value"` for a map's and `"inner"` for what may be null. A type written in place, and a named
     * type's own, is at the place of what holds it. Each part is listed before what it holds, the
     * named types in the order of their names' bytes, before the document's own.
     */
    final class Opened
    {
        private function __construct()
        {
        }

        /**
         * The place of each closed set of strings, `null` among them or not, that is opened, and so
         * holds any string.
         *
         * @return list<list<string>>
         */
        public function open(): array
        {
        }

        /**
         * Each union that is opened: its place, `at`, and what it tells its values apart by, `known`:
         * the values of its tag, or, where it has none, each string an option is and the name of each
         * object's one member. A value of any other is one the union does not name.
         *
         * @return list<array{at: list<string>, known: list<string>}>
         */
        public function unions(): array
        {
        }
    }
    /**
     * The names of one scope of generated code, the constants of a class or the fields of a struct:
     * no two of them are one name. A name that is taken is numbered ({@see Scope::numbered()}) or
     * refused with why ({@see Scope::reported()}), as each call asks. The first is handed a name its
     * caller cased, and the second a text that it cases itself.
     *
     * A name is ASCII letters, digits and `_`, as no two languages take the same names beyond them.
     * Two names differ as the language tells them apart in the place: by every byte, but in PHP's
     * types and functions. A scope does not nest: the names an inner one must stay clear of are
     * handed to {@see Scope::keeping()}.
     */
    final class Scope
    {
        /** How many names a scope holds where nothing else is asked for. */
        public const int NAMES = 1024;

        /** How many bytes a name is at most where nothing else is asked for. */
        public const int LENGTH = 255;

        /** The language its names are of. */
        public readonly Language $language;

        /** The place its names stand in. */
        public readonly Place $place;

        /** Whether two names that differ in the case of ASCII alone are one. */
        public readonly bool $folds;

        /** A scope of the names of `place` in `language`. */
        public function __construct(Language $language, Place $place)
        {
        }

        /**
         * A scope in which two names that differ in the case of ASCII alone are one, also where the
         * language tells them apart: for PHP's methods, and for names that files are named after, on a
         * disk that folds case.
         */
        public static function folded(Language $language, Place $place): self
        {
        }

        /**
         * This scope, with `names` kept for the caller beside the words the language keeps: what the
         * generated code names for itself, or the names of a scope around this one. One is numbered
         * with `_` after it, and reported as reserved.
         *
         * @param list<string> $names
         */
        public function keeping(array $names): self
        {
        }

        /**
         * This scope, holding `names` names and a name of `length` bytes at most.
         *
         * @throws ValueError where a bound is below zero
         */
        public function bounded(int $names, int $length): self
        {
        }

        /**
         * Takes the name that `name` gives, which `source` is cased as in `casing`: written with `_`
         * before a digit it starts with and clear of the words that are kept, as
         * {@see Language::identifier()} writes one, and with the first number from 2 that frees it
         * where it is taken, a word after it as `casing` joins one (`user_id_2`, `userId2`).
         *
         * @throws Unnamed of kind `empty`, `malformed`, `full` or `long`, and nothing is taken then
         */
        public function numbered(
            #[SensitiveParameter]
            string $name,
            Casing $casing,
            #[SensitiveParameter]
            string $source,
        ): Named {
        }

        /**
         * Takes the name that `text` is in `casing`, for `source`, as it is: nothing is numbered and
         * nothing respelled. The text is cased here, so `a.b` and `a_b` are one name in snake case, and
         * the second is refused with the first's source beside its own.
         *
         * @throws Unnamed of the first kind that holds: `malformed` with the character it `held`, for
         *                 a text that holds a letter, a number or a combining mark beyond ASCII,
         *                 then `empty`, `malformed`, `long`, `reserved`, `taken` or `full`. Nothing
         *                 is taken then: the scope is as it was
         */
        public function reported(
            #[SensitiveParameter]
            string $text,
            Casing $casing,
            #[SensitiveParameter]
            string $source,
        ): Named {
        }
    }

    /** A name a {@see Scope} took, and what it yielded to where it was numbered. */
    final class Named
    {
        /** The name that was taken. */
        public readonly string $name;

        /** The name it would have had, where another source had it, and null where it has no number. */
        public readonly ?string $wanted;

        /** The source that has the name this one wanted. */
        public readonly ?string $first;

        private function __construct()
        {
        }
    }

    /**
     * A source a {@see Scope} gives no name, and why, by its kind: `empty` (the text gives a name of
     * nothing), `taken` (another source has the name), `reserved` (a word the language or the caller
     * keeps), `malformed` (no name in every language, or a text that holds a character beyond ASCII
     * a name would leave out), `long` or `full` (over a bound of the scope).
     */
    final class Unnamed extends RuntimeException implements Explain, Refusal
    {
        /** The name that is not taken, as it was handed over or would be written, where there is one. */
        public readonly ?string $name;

        /** The source that is given no name. */
        public readonly string $source;

        /** The source that has the name, where the name is taken. */
        public readonly ?string $first;

        /** The bound the name or the scope is over, where it is over one. */
        public readonly ?int $most;

        /**
         * The first character of a reported text that a name would leave out, where that is why it
         * is malformed: a letter, a number or a combining mark beyond ASCII.
         */
        public readonly ?string $held;

        private function __construct()
        {
        }

        /** Its kind, the same in every language. */
        public function kind(): string
        {
        }

        /**
         * This refusal, explained as the problem `code`: what happened, what it means and what to do,
         * with its message as the detail.
         */
        public function explain(Code $code): Problem
        {
        }

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
        {
        }
    }
}
