// The types of a client, written from a schema's model in each language, as the Rust crate's
// `Generator` writes them.

import { byBytes } from '@nightworksio/lunarlight-shared';
import type { Model } from '@nightworksio/lunarlight-schema';

import { GENERATED, type Language } from './escape.ts';
import { Collided } from './generate/collision.ts';
import { type File, NAMESPACE, ROOT } from './generate/file.ts';
import { phpFiles } from './generate/php.ts';
import { Plan } from './generate/plan.ts';
import { pythonFiles } from './generate/python.ts';
import { rustFiles, type Styled } from './generate/rust.ts';
import { secretive, Shown } from './generate/secret.ts';
import { shapesFiles } from './generate/shapes.ts';
import { typescriptFiles } from './generate/typescript.ts';
import { identifier } from './reserved.ts';

export { Collided, type Collision } from './generate/collision.ts';
export type { File } from './generate/file.ts';
export { Shown } from './generate/secret.ts';

/** A language whose types are written. */
type Generated = (typeof GENERATED)[number];

/** The languages that have types of what a JSON reader gives, beside the classes of their own. */
const SHAPED: ReadonlySet<Language> = new Set(['php', 'python']);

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
     * value is, and types that name one another in a circle are `mixed` where it closes.
     *
     * Python is then written as types of the dicts `json.loads` makes: a `TypedDict` for each object,
     * by the names the JSON has, a field that may be left out a `NotRequired` one, and a closed set
     * and a union as they are without it. The other languages write what they do without it.
     *
     * An array and a dict print whole whatever holds them, so a model that holds a secret is refused
     * as {@link Shown}, unless {@link shapesWithSecrets} asks for it in Python.
     */
    readonly shapes?: boolean;
    /**
     * Whether Python's shapes are written of a model that holds a secret too, for a client whose every
     * answer is a dict: each such type says so in its doc, and beside them are `_HIDDEN`, the paths of
     * the secrets in each type by its name, `_redacted(name, value)`, a copy of a value to print with
     * `[REDACTED]` in place of each, and `_hiding(name, value)`, the value in a dict that prints as
     * that copy does and is else the dict it is. Both hide a marked member by its name too, wherever
     * it turns up in the value. It asks for `shapes`; PHP's have no such table, and
     * are refused all the same.
     */
    readonly shapesWithSecrets?: boolean;
    /**
     * Whether a field that may be left out is what its schema's `default` says where it is, rather
     * than left out: serde's `default` in Rust, the field's own in Python and PHP, and `@default` in
     * its doc in TypeScript, whose interfaces hold no value. A `default` its type does not hold, one
     * that is a list or an object of something, and one of a union, of any value or of a secret is
     * passed over. Whoever reads the value cannot tell one left out from one that says its default.
     */
    readonly defaults?: boolean;
    /**
     * Whether Rust has one `Option` for a field that may be left out or null, which are then read
     * alike and written by leaving the field out. Without it such a field is an option of an option,
     * for a service to which a null says to clear what is there.
     */
    readonly singleOption?: boolean;
    /**
     * Whether Rust writes the fields of a tagged union's variant in the variant, `Circle { radius }`,
     * rather than in a struct of its own. serde refuses a member it does not know for a whole enum or
     * for none of it, so one is refused only where every variant is closed. An open union keeps a
     * struct for each, which is what it is read as.
     */
    readonly fieldsInPlace?: boolean;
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

/**
 * A language a generator writes no types in, so no file is written: {@link GENERATED} has those it
 * does.
 */
export class Unwritten extends Error {
    readonly kind = 'unwritten';
    readonly language: Language;

    constructor(language: Language) {
        super(`no types are written in ${language}`);
        this.name = 'Unwritten';
        this.language = language;
    }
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
 * What the model marks as a secret, {@link Schema.readAll} naming the keyword that marks one, is in
 * no printed form of a type: `_Secret`, which a `Debug` or a log shows as `[REDACTED]`, in Rust and
 * TypeScript, and a field no `repr` has in Python and no `var_dump` or `print_r` in PHP.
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
    /** Whether shapes that hold a secret are written. */
    readonly #secrets: boolean;
    readonly #live: boolean;
    readonly #defaults: boolean;
    readonly #styled: Styled;

    constructor(language: Language, options: Options = {}) {
        this.language = language;
        this.#root = options.root ?? ROOT;
        this.#numbered = options.numbered ?? false;
        this.#open = options.open ?? false;
        this.#secrets = language === 'python' && (options.shapesWithSecrets ?? false);
        const shapes = (options.shapes ?? false) || (options.shapesWithSecrets ?? false);
        this.#shapes = SHAPED.has(language) && shapes;
        this.#live = options.liveMarkdown ?? false;
        this.#defaults = options.defaults ?? false;
        this.#styled = {
            singleOption: options.singleOption ?? false,
            fieldsInPlace: options.fieldsInPlace ?? false,
        };
        const segments = (options.namespace ?? '')
            .split('\\')
            .flatMap((segment) => identifier('php', segment, 'pascal', 'type') ?? []);
        this.#namespace = segments.length === 0 ? NAMESPACE : segments.join('\\');
    }

    /**
     * The files of the types of `model`, in the order of their paths.
     *
     * @throws Unwritten where the language is none of {@link GENERATED}
     * @throws Collided where the language writes two names of the model alike, with every such two
     * @throws Shown where shapes are asked for of a model that holds a secret, and not by name
     */
    files(model: Model): File[] {
        const language = this.language;
        if (!isGenerated(language)) {
            throw new Unwritten(language);
        }
        const asked = {
            open: this.#open,
            shapes: this.#shapes,
            live: this.#live,
            defaults: this.#defaults,
        };
        const plan = Plan.of(model, language, this.#root, asked);
        if (!this.#numbered && plan.collisions.length > 0) {
            throw new Collided(plan.collisions);
        }
        if (this.#shapes && !this.#secrets && plan.secret) {
            throw new Shown(secretive(plan));
        }
        return this.#written(plan, language).sort((one, other) => byBytes(one.path, other.path));
    }

    #written(plan: Plan, language: Generated): File[] {
        switch (language) {
            case 'rust':
                return rustFiles(plan, this.#styled);
            case 'typescript':
                return typescriptFiles(plan);
            case 'php':
                return this.#shapes
                    ? shapesFiles(plan, this.#namespace)
                    : phpFiles(plan, this.#namespace);
            case 'python':
                return pythonFiles(plan, this.#shapes);
        }
    }

    /**
     * The files of the types of `model`, each read back by `grammar`, the language's own, before
     * any is kept: `grammar` answers what it says of a file it does not read, or `undefined`.
     *
     * @throws Unwritten, Collided and Shown as {@link files} does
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

function isGenerated(language: Language): language is Generated {
    return (GENERATED as readonly Language[]).includes(language);
}
