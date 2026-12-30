// The types of a client, written from a schema's model in each language, as the Rust crate's
// `Generator` writes them.

import { byBytes } from '@nightworksio/lunarlight-shared';
import type { Model } from '@nightworksio/lunarlight-schema';

import type { Language } from './escape.ts';
import { Collided } from './generate/collision.ts';
import { type File, NAMESPACE, ROOT } from './generate/file.ts';
import { phpFiles } from './generate/php.ts';
import { Plan } from './generate/plan.ts';
import { pythonFiles } from './generate/python.ts';
import { rustFiles } from './generate/rust.ts';
import { shapesFiles } from './generate/shapes.ts';
import { typescriptFiles } from './generate/typescript.ts';
import { identifier } from './reserved.ts';

export { Collided, type Collision } from './generate/collision.ts';
export type { File } from './generate/file.ts';

/** What a generator is asked for beside its language. */
export interface Options {
    /** The name of the document's type where the model gives it none, `Root` by default. */
    readonly root?: string;
    /**
     * The PHP namespace the classes are written in, its segments parted by `\` and each cased as a
     * class's name is; `Types` where none holds a word.
     */
    readonly namespace?: string;
    /**
     * Whether a name the language writes as it writes another takes the first number from 2 that
     * frees it, rather than being refused: for a schema a caller reads and cannot change, as which
     * of two is numbered can change when a third is added.
     */
    readonly numbered?: boolean;
    /**
     * Whether the types hold what a later version of the schema may say, for a client of a service
     * that is released apart from it. A closed set of strings holds any other string:
     * `_Unrecognised` in TypeScript, which a comparison with one of the set leaves out, a variant
     * `Unrecognised` in Rust, and `string` or `str` beside it in PHP and Python. A tagged union
     * holds a value of any other tag, whole, in a type of its own named after it
     * (`ShapeUnrecognised`), a variant in Rust, and so does an untagged union whose every option
     * has a key of its own. Any other untagged union is read by the first option that takes a
     * value, so it is as it is, and so is what its options hold where two of them are one kind of
     * JSON value.
     */
    readonly open?: boolean;
    /**
     * Whether PHP is written as phpstan's types of the arrays `json_decode` makes of the JSON, for a
     * client that hands those on and builds no object of them: one file, `Shapes.php`, whose
     * interface carries a `@phpstan-type` for each type, for a class to take with
     * `@phpstan-import-type`. An object is `array{…}` by the names the JSON has, without what the
     * schema allows and does not name, a closed set of strings is a union of them, and a number is
     * `float|int`. What an open type holds beside what it names is `_Unrecognised`, a string no
     * value is, and types that name one another in a circle are `mixed` where it closes. The other
     * languages write what they do without it.
     */
    readonly shapes?: boolean;
    /**
     * Whether each description is written as its schema has it, for a caller who vouches for the
     * schema: its Markdown is read as Markdown, and is not written through `inert`. What that gives
     * up is what `inert` holds off, but for a test of the crate the types are in. A fenced block of
     * a description, and one indented by four spaces, is a block of code, but in Rust: rustdoc runs
     * one as a test, so there the marks of a fence are written as text and the indentation is cut
     * short, and `cargo test` finds none. In Python a line after `>>>` is one `doctest` runs; a
     * line that starts with `@` is a tag to PHPDoc, JSDoc and TSDoc; a link is shown as a link, and
     * HTML as HTML. So a schema from anywhere is never written so.
     *
     * The comment itself stays the generator's: a `*\/`, a `"""`, a character that ends a line, a
     * control character and one that changes the direction of text are written as the writer's `doc`
     * writes them, and no description ends its comment or hides what follows it.
     */
    readonly liveMarkdown?: boolean;
}

/** A file that a language's grammar did not read back, and what it said of it. */
export class Unread extends Error {
    readonly path: string;
    readonly reason: string;

    constructor(path: string, reason: string) {
        super(`${path} is not read back: ${reason}`);
        this.name = 'Unread';
        this.path = path;
        this.reason = reason;
    }
}

/**
 * Writes the types of a schema's {@link Model} in one language, a file for each type, as a client
 * reads and writes the JSON the schema checks: serde's structs and enums in Rust, interfaces in
 * TypeScript, final readonly classes with phpstan's types in PHP, and dataclasses in Python. A
 * field that may be left out is told apart from one that may be null in each. Two names of the
 * schema that the language writes alike are refused as {@link Collided}, unless it is asked to
 * number them.
 *
 * ```ts
 * const files = new Generator('typescript', { root: 'Pet' }).files(Schema.read(text).model());
 * ```
 */
export class Generator {
    readonly language: Language;
    readonly #root: string;
    readonly #namespace: string;
    readonly #numbered: boolean;
    readonly #open: boolean;
    readonly #shapes: boolean;
    readonly #live: boolean;

    constructor(language: Language, options: Options = {}) {
        this.language = language;
        this.#root = options.root ?? ROOT;
        this.#numbered = options.numbered ?? false;
        this.#open = options.open ?? false;
        this.#shapes = language === 'php' && (options.shapes ?? false);
        this.#live = options.liveMarkdown ?? false;
        const segments = (options.namespace ?? '')
            .split('\\')
            .flatMap((segment) => identifier('php', segment, 'pascal', 'type') ?? []);
        this.#namespace = segments.length === 0 ? NAMESPACE : segments.join('\\');
    }

    /**
     * The files of the types of `model`, in the order of their paths.
     *
     * @throws Collided where the language writes two names of the model alike, with every such two
     */
    files(model: Model): File[] {
        const asked = { open: this.#open, shapes: this.#shapes, live: this.#live };
        const plan = Plan.of(model, this.language, this.#root, asked);
        if (!this.#numbered && plan.collisions.length > 0) {
            throw new Collided(plan.collisions);
        }
        return this.#written(plan).sort((one, other) => byBytes(one.path, other.path));
    }

    #written(plan: Plan): File[] {
        switch (this.language) {
            case 'rust':
                return rustFiles(plan);
            case 'typescript':
                return typescriptFiles(plan);
            case 'php':
                return this.#shapes
                    ? shapesFiles(plan, this.#namespace)
                    : phpFiles(plan, this.#namespace);
            case 'python':
                return pythonFiles(plan);
        }
    }

    /**
     * The files of the types of `model`, each read back by `grammar`, the language's own, before
     * any is kept: `grammar` answers what it says of a file it does not read, or `undefined`.
     *
     * @throws Collided as {@link files} does
     * @throws Unread for the first file `grammar` does not read
     */
    kept(model: Model, grammar: (file: File) => string | undefined): File[] {
        const files = this.files(model);
        for (const file of files) {
            const reason = grammar(file);
            if (reason !== undefined) {
                throw new Unread(file.path, reason);
            }
        }
        return files;
    }
}
