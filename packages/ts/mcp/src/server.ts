// What a server offers: its tools, its resources and their templates, and its prompts, each held to
// the limits as it is given.

import { holdsControl, longerThan } from '@nightworksio/lunarlight-bytes';
import { parse } from '@nightworksio/lunarlight-json';
import { Schema, type SchemaError } from '@nightworksio/lunarlight-schema';

import { McpError } from './error.ts';
import { Limits } from './limits.ts';
import { isObject } from './read.ts';
import { squeezed } from './wire.ts';

/** Who a server is: its name and its version, and a title to show. */
export interface Info {
    readonly name: string;
    readonly version: string;
    /** What it is shown to people as. */
    readonly title?: string | undefined;
}

/**
 * A tool: its name, what it does, the schema of its arguments, and the schema of what it gives
 * where it promises one. Each schema is a JSON Schema as text, read when the tool is given to a
 * server.
 */
export interface Tool {
    readonly name: string;
    /** The JSON Schema its arguments meet. */
    readonly input: string;
    /** The JSON Schema what it gives meets, where it promises one. */
    readonly output?: string | undefined;
    /** What it is shown to people as. */
    readonly title?: string | undefined;
    readonly description?: string | undefined;
}

/** A resource: its URI, its name, and what is said of it. */
export interface Resource {
    readonly uri: string;
    readonly name: string;
    /** What it is shown to people as. */
    readonly title?: string | undefined;
    readonly description?: string | undefined;
    /** Its media type. */
    readonly mime?: string | undefined;
}

/**
 * A template of resources: a URI template (RFC 6570) a client fills as its `uri`, its name, and
 * what is said of it. It is listed as it is given; which URIs it stands for is the application's
 * to say when one is read.
 */
export type Template = Resource;

/** An argument a prompt takes, which a client may leave out unless it is `required`. */
export interface Argument {
    readonly name: string;
    readonly description?: string | undefined;
    /** Whether a client must give it. */
    readonly required?: boolean | undefined;
}

/** A prompt: its name, what is said of it, and the arguments it takes, in their order. */
export interface Prompt {
    readonly name: string;
    /** What it is shown to people as. */
    readonly title?: string | undefined;
    readonly description?: string | undefined;
    readonly arguments?: readonly Argument[] | undefined;
}

/**
 * A tool a server offers, with its schemas read.
 *
 * @internal
 */
export interface Offered {
    readonly name: string;
    readonly title: string | undefined;
    readonly description: string | undefined;
    /** The schema of its arguments: on one line, and read. */
    readonly input: Read;
    /** The schema of what it gives, where it promises one. */
    readonly output: Read | undefined;
}

/**
 * A tool's schema: on one line, as a list writes it, and read.
 *
 * @internal
 */
export interface Read {
    readonly text: string;
    readonly schema: Schema;
}

/**
 * A prompt a server offers, with the arguments it takes.
 *
 * @internal
 */
export interface Taking {
    readonly name: string;
    readonly title: string | undefined;
    readonly description: string | undefined;
    readonly arguments: readonly Argument[];
}

/** What a server holds. */
interface Parts {
    readonly info: Info;
    readonly instructions: string | undefined;
    readonly limits: Limits;
    readonly changing: boolean;
    readonly tools: readonly Offered[];
    readonly resources: readonly Resource[];
    readonly templates: readonly Resource[];
    readonly prompts: readonly Taking[];
}

/**
 * What a server offers, and who it is.
 *
 * It is built once and read by every session, and a server whose lists change is built anew and
 * handed to the sessions in its place: each method that adds to it answers a new server. Each entry
 * is held to the limits as it is given, so a server that was built lists nothing a session cannot
 * write.
 */
export class Server {
    #parts: Parts;

    /** A server that is `info` and offers nothing yet, within `limits`. */
    constructor(info: Info, limits: Limits = new Limits()) {
        this.#parts = {
            info: { name: info.name, version: info.version, title: info.title },
            instructions: undefined,
            limits,
            changing: false,
            tools: [],
            resources: [],
            templates: [],
            prompts: [],
        };
    }

    /** The same server, telling a client how to use it with `instructions`. */
    instructions(instructions: string): Server {
        return this.#with({ instructions });
    }

    /**
     * The same server, saying that its lists change: it offers tools, resources and prompts even
     * where it has none yet, and a session announces a list that changed.
     */
    changing(): Server {
        return this.#with({ changing: true });
    }

    /**
     * The same server, offering `tool` after its tools.
     *
     * @throws {McpError} `bad_name` where its name is empty, longer than the limits take or holds
     * a control character; `too_many` where the server has as many tools as the limits take;
     * `duplicate` where a tool has that name; and `bad_schema` where a schema of it is not a JSON
     * Schema object `schema` reads, with the kind of `schema`'s refusal as its detail
     */
    tool(tool: Tool): Server {
        const { tools, limits } = this.#parts;
        named(tool.name, limits.mostName());
        this.#room(tools);
        once(tools.every((held) => held.name !== tool.name));
        const offered: Offered = {
            name: tool.name,
            title: tool.title,
            description: tool.description,
            input: this.#schema(tool.input),
            output: tool.output === undefined ? undefined : this.#schema(tool.output),
        };
        return this.#with({ tools: [...tools, offered] });
    }

    /**
     * The same server, offering `resource` after its resources.
     *
     * @throws {McpError} `bad_name` where its URI or its name is empty, longer than the limits
     * take or holds a control character; `too_many` where the server has as many resources as the
     * limits take; and `duplicate` where a resource has that URI
     */
    resource(resource: Resource): Server {
        return this.#with({ resources: this.#located(resource, this.#parts.resources) });
    }

    /**
     * The same server, offering `template` after its templates.
     *
     * @throws {McpError} as {@link Server.resource}, among the templates
     */
    template(template: Template): Server {
        return this.#with({ templates: this.#located(template, this.#parts.templates) });
    }

    /**
     * The same server, offering `prompt` after its prompts.
     *
     * @throws {McpError} `bad_name` where its name or an argument's is empty, longer than the
     * limits take or holds a control character; `duplicate` where a prompt has that name or two of
     * its arguments have one; and `too_many` where the server has as many prompts, or the prompt
     * more arguments, than the limits take
     */
    prompt(prompt: Prompt): Server {
        const { prompts, limits } = this.#parts;
        named(prompt.name, limits.mostName());
        this.#room(prompts);
        once(prompts.every((held) => held.name !== prompt.name));
        const taken = (prompt.arguments ?? []).map(({ name, description, required }): Argument => ({
            name,
            description,
            required,
        }));
        if (taken.length > limits.mostEntries()) {
            throw new McpError('too_many');
        }
        const before = new Set<string>();
        for (const argument of taken) {
            named(argument.name, limits.mostName());
            once(!before.has(argument.name));
            before.add(argument.name);
        }
        const taking: Taking = {
            name: prompt.name,
            title: prompt.title,
            description: prompt.description,
            arguments: taken,
        };
        return this.#with({ prompts: [...prompts, taking] });
    }

    /** The limits it was built within, which its sessions read within too. */
    limits(): Limits {
        return this.#parts.limits;
    }

    /**
     * Who it is.
     *
     * @internal
     */
    info(): Info {
        return this.#parts.info;
    }

    /**
     * How a client is told to use it, where it says.
     *
     * @internal
     */
    told(): string | undefined {
        return this.#parts.instructions;
    }

    /**
     * Whether its lists change.
     *
     * @internal
     */
    changes(): boolean {
        return this.#parts.changing;
    }

    /**
     * Its tools, in the order they were given.
     *
     * @internal
     */
    tools(): readonly Offered[] {
        return this.#parts.tools;
    }

    /**
     * Its resources, in the order they were given.
     *
     * @internal
     */
    resources(): readonly Resource[] {
        return this.#parts.resources;
    }

    /**
     * Its templates, in the order they were given.
     *
     * @internal
     */
    templates(): readonly Resource[] {
        return this.#parts.templates;
    }

    /**
     * Its prompts, in the order they were given.
     *
     * @internal
     */
    prompts(): readonly Taking[] {
        return this.#parts.prompts;
    }

    /** A server that holds what this one does, but for `change`. */
    #with(change: Partial<Parts>): Server {
        const server = new Server(this.#parts.info, this.#parts.limits);
        server.#parts = { ...this.#parts, ...change };
        return server;
    }

    /** Refuses one more entry where `held` of its kind fill the limits. */
    #room(held: readonly unknown[]): void {
        if (held.length >= this.#parts.limits.mostEntries()) {
            throw new McpError('too_many');
        }
    }

    /**
     * `among` with `resource` after them, refused where its URI or its name cannot be listed, the
     * list is full, or one of `among` has its URI.
     */
    #located(resource: Resource, among: readonly Resource[]): readonly Resource[] {
        const { limits } = this.#parts;
        named(resource.uri, limits.mostUri());
        named(resource.name, limits.mostName());
        this.#room(among);
        once(among.every((held) => held.uri !== resource.uri));
        const { uri, name, title, description, mime } = resource;
        return [...among, { uri, name, title, description, mime }];
    }

    /**
     * `text` read as a tool's schema: as `schema` reads it, and on one line. A schema that is
     * `true` or `false` is refused as well, since the protocol lists an object.
     */
    #schema(text: string): Read {
        let schema: Schema;
        try {
            schema = Schema.read(text);
        } catch (error) {
            // Reading a schema throws nothing but why it is not taken.
            throw new McpError('bad_schema', (error as SchemaError).kind);
        }
        if (!isObject(text, this.#parts.limits.json(), parse)) {
            throw new McpError('bad_schema', 'invalid');
        }
        return { text: squeezed(text), schema };
    }
}

/**
 * Refuses `text` as a name or a URI where it is empty, longer than `most` bytes, or holds a control
 * character, which no list shows and which would end a header or a line it is written into.
 */
function named(text: string, most: number): void {
    if (text === '' || longerThan(text, most) || holdsControl(text)) {
        throw new McpError('bad_name');
    }
}

/** Refuses a name where `unique` says another entry has it. */
function once(unique: boolean): void {
    if (!unique) {
        throw new McpError('duplicate');
    }
}
