<?php

// The classes ext-lunarlight registers for `codegen`, as PHP declares them, for an analysis and
// for an editor, under `Lunarlight\Codegen\`. A plain value is a `readonly` property, which the
// extension serves by a getter. It is never loaded: the extension defines these classes. The
// extension's `tests/StubTest.php` holds each class, property and method here to the extension's
// own.

declare(strict_types=1);

namespace Lunarlight\Codegen {
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use RuntimeException;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /**
     * How the words of a name are joined, by the name every language gives the casing. Each joins
     * the words {@see Casing::words()} finds, so a name in any case is written in any other the same
     * way in every language. Upper and lower case are those of ASCII, which is all a word holds.
     */
    enum Casing: string
    {
        /** `user_id`: lower case, joined by `_`. */
        case Snake = 'snake';

        /** `USER_ID`: upper case, joined by `_`. */
        case ScreamingSnake = 'screaming_snake';

        /** `user-id`: lower case, joined by `-`, for files, packages and addresses rather than names. */
        case Kebab = 'kebab';

        /** `userId`: the first word in lower case, each after it with its first letter in upper case. */
        case Camel = 'camel';

        /**
         * `UserId`: each word with its first letter in upper case and the rest in lower case, an
         * acronym among them (`HttpServer`).
         */
        case Pascal = 'pascal';

        /**
         * `text` in this casing: its words, joined. In camel and Pascal case a word that starts with a
         * digit runs into the one before it, and `_` stands between a word that ends in a digit and
         * one that starts with one, so that `v1.2` is `v1_2`.
         */
        public function of(#[SensitiveParameter] string $text): string
        {
        }

        /**
         * The words of `text`, each as it is written there: runs of ASCII letters and digits, split
         * where an upper-case letter follows a lower-case one (`userId`) or starts a word after an
         * acronym (`HTTPServer`), a digit carrying on its word (`HTTP2`, `2fa`). Every other
         * character parts two words and belongs to neither, beyond ASCII among them.
         *
         * @return list<string>
         */
        public static function words(#[SensitiveParameter] string $text): array
        {
        }
    }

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

        /**
         * How a level of the language's code is indented where nothing else is asked for: four spaces
         * in Rust, PHP and Python, and two in TypeScript, as Prettier writes it.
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
     * itself, so calls chain.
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
    final class Unread extends RuntimeException implements Explain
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
    final class Collided extends RuntimeException implements Explain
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

        /** A generator of `language`, which names the document's type `Root` and writes PHP in `Types`. */
        public function __construct(Language $language)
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
         * value is, and types that name one another in a circle are `mixed` where it closes. The other
         * languages write what they do without it.
         */
        public function shapes(): self
        {
        }

        /**
         * The files of the types of the schema `documents` hold, each its name and its text, read from
         * the one `entry` names, or from the first, in the order of their paths. A name PHP keeps as
         * an integer key is read as its digits.
         *
         * @param array<array-key, string> $documents
         * @return list<File>
         * @throws Collided where two names are written alike and this generator does not number them
         * @throws ValueError where the documents are not a schema, or a text is not UTF-8
         * @throws TypeError where a document's text is no string
         */
        public function files(#[SensitiveParameter] array $documents, ?string $entry = null): array
        {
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
         * @throws Unread for the first file `grammar` does not read
         * @throws ValueError where the documents are not a schema, or a text is not UTF-8
         * @throws TypeError where a document's text is no string, `grammar` is no callable, or it
         *                   answers neither null nor a string
         */
        public function kept(#[SensitiveParameter] array $documents, callable $grammar, ?string $entry = null): array
        {
        }
    }
}
