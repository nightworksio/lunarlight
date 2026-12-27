// What this package answers for a vector of `vectors/mcp/`, whose shapes are written at the head of
// `crates/lunarlight-mcp/tests/vectors.rs`. Each case is of the kind its directories name, which
// `cases.ts` hands over as `kind`.

import { fromBase64 } from '@nightworksio/lunarlight-encoding';

import { assertingFormats } from '../../schema/src/formats.ts';
import {
    type Fields,
    type Places,
    drawing,
    fields,
    hexBytes,
    list,
    number,
    optional,
    placesNamed,
    text,
} from '../../tools/vectors.ts';
import {
    type Ask,
    type Bounds,
    Content,
    Contents,
    Exchange,
    type Hints,
    Limits,
    McpError,
    type Outcome,
    Prompted,
    type Revision,
    Server,
    Session,
    type Step,
    ToolResult,
    http,
    negotiate,
    revisionNamed,
    stdio,
} from '../src/index.ts';

/**
 * What a refusal names beside its kind: the schema reader's word for a server that was not built,
 * where it has one.
 */
export const places: Places = placesNamed('detail');

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...given } = input;
    switch (text(kind)) {
        case 'negotiate':
            return negotiate(text(fields(given, ['requested'])['requested']));
        case 'session':
            return session(fields(given, ['server', 'resumed', 'lines', 'steps']));
        case 'exchange':
            return exchange(fields(given, ['server', 'headers', 'body', 'steps']));
        case 'refused':
            return refused(fields(given, ['server']));
        case 'stdio/read':
            return read(fields(given, ['bytes', 'chunks', 'finish']));
        case 'stdio/write':
            return stdio.line(text(fields(given, ['message'])['message']));
        case 'http/judge':
            return judge(fields(given, ['origins', 'stateless', 'method', 'headers']));
        case 'http/begins': {
            const { body, bytes } = fields(given, ['body', 'bytes']);
            return http.begins(text(body), limits({ bytes }));
        }
        case 'http/exchange': {
            const { headers, body, bytes } = fields(given, ['headers', 'body', 'bytes']);
            const entry = new http.Gate().judge('POST', pairs(headers));
            return http.exchangeOf(entry, text(body), limits({ bytes })) !== undefined;
        }
        case 'http/session-id':
            return sessionId(fields(given, ['draw', 'read']));
        case 'http/stream':
            return stream(fields(given, ['number', 'limits', 'state', 'steps']));
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

/** Each bound a vector may set, by the name of its setter. */
const BOUNDS = [
    'bytes',
    'depth',
    'entries',
    'page',
    'name',
    'uri',
    'pending',
    'batch',
    'events',
    'held',
] as const;

/** The limits `given` names, each bound the default where it names none. */
function limits(given: unknown): Limits {
    const named = fields(given ?? {}, BOUNDS);
    const bounds: Partial<Record<keyof Bounds, number>> = {};
    for (const bound of BOUNDS) {
        if (named[bound] !== undefined) {
            bounds[bound] = number(named[bound]);
        }
    }
    return new Limits(bounds);
}

/**
 * The server `given` describes, built as its entries come: tools, resources, templates, prompts.
 */
function server(given: unknown): Server {
    const described = fields(given, [
        'name',
        'version',
        'title',
        'instructions',
        'changing',
        'fresh_ms',
        'shared',
        'limits',
        'tools',
        'resources',
        'templates',
        'prompts',
    ]);
    const info = {
        name: text(described['name']),
        version: text(described['version']),
        title: optional(described['title']),
    };
    let built = new Server(info, limits(described['limits']));
    if (described['instructions'] !== undefined) {
        built = built.instructions(text(described['instructions']));
    }
    if (described['changing'] === true) {
        built = built.changing();
    }
    if (described['fresh_ms'] !== undefined) {
        built = built.freshFor(number(described['fresh_ms']));
    }
    if (described['shared'] === true) {
        built = built.shared();
    }
    for (const tool of list(described['tools'])) {
        const {
            name,
            input,
            formats,
            output,
            title,
            description,
            hints: hinted,
        } = fields(tool, ['name', 'input', 'formats', 'output', 'title', 'description', 'hints']);
        built = built.tool({
            name: text(name),
            input: text(input),
            formats: formats === true ? assertingFormats : undefined,
            output: optional(output),
            title: optional(title),
            description: optional(description),
            hints: hinted === undefined ? undefined : hints(hinted),
        });
    }
    for (const resource of list(described['resources'])) {
        built = built.resource(located(resource));
    }
    for (const template of list(described['templates'])) {
        built = built.template(located(template));
    }
    for (const prompt of list(described['prompts'])) {
        const {
            name,
            title,
            description,
            arguments: taken,
        } = fields(prompt, ['name', 'title', 'description', 'arguments']);
        built = built.prompt({
            name: text(name),
            title: optional(title),
            description: optional(description),
            arguments: list(taken).map((argument) => {
                const one = fields(argument, ['name', 'description', 'required']);
                return {
                    name: text(one['name']),
                    description: optional(one['description']),
                    required: one['required'] === true,
                };
            }),
        });
    }
    return built;
}

/** The hints `given` says, each true or false. */
function hints(given: unknown): Hints {
    const said = fields(given, ['read_only', 'destructive', 'idempotent', 'open_world']);
    const so = (value: unknown): boolean | undefined =>
        value === undefined ? undefined : value === true;
    return {
        readOnly: so(said['read_only']),
        destructive: so(said['destructive']),
        idempotent: so(said['idempotent']),
        openWorld: so(said['open_world']),
    };
}

/** The resource or the template `given` describes. */
function located(given: unknown): {
    readonly uri: string;
    readonly name: string;
    readonly title: string | undefined;
    readonly description: string | undefined;
    readonly mime: string | undefined;
} {
    const { uri, name, title, description, mime } = fields(given, [
        'uri',
        'name',
        'title',
        'description',
        'mime',
    ]);
    return {
        uri: text(uri),
        name: text(name),
        title: optional(title),
        description: optional(description),
        mime: optional(mime),
    };
}

/** The revision `name` names. */
function revision(name: unknown): Revision {
    const named = revisionNamed(text(name));
    if (named === undefined) {
        throw new TypeError(`${String(name)}: no revision`);
    }
    return named;
}

/** The bytes `value` writes in base64. */
function unbase64(value: unknown): Uint8Array {
    const bytes = fromBase64(text(value));
    if (bytes === undefined) {
        throw new TypeError(`${String(value)} is no base64`);
    }
    return bytes;
}

/** The contents `given` describes: text, or bytes in base64. */
function contents(given: unknown): Contents {
    const { uri, mime, text: said, blob } = fields(given, ['uri', 'mime', 'text', 'blob']);
    return blob === undefined
        ? Contents.text(text(uri), optional(mime), text(said))
        : Contents.blob(text(uri), optional(mime), unbase64(blob));
}

/** The block of content `given` describes. */
function content(given: unknown): Content {
    const block = fields(given, ['text', 'image', 'audio', 'mime', 'link', 'embedded']);
    if (block['text'] !== undefined) {
        return Content.text(text(block['text']));
    }
    if (block['image'] !== undefined) {
        return Content.image(unbase64(block['image']), text(block['mime']));
    }
    if (block['audio'] !== undefined) {
        return Content.audio(unbase64(block['audio']), text(block['mime']));
    }
    if (block['link'] !== undefined) {
        const { uri, name, mime } = fields(block['link'], ['uri', 'name', 'mime']);
        return Content.link(text(uri), text(name), optional(mime));
    }
    return Content.embedded(contents(block['embedded']));
}

/** The outcome `given` describes. */
function outcome(given: unknown): Outcome {
    if (given === 'failed' || given === 'not_found') {
        return given;
    }
    const described = fields(given, ['tool', 'resource', 'prompt']);
    if (described['tool'] !== undefined) {
        const tool = fields(described['tool'], ['content', 'structured', 'failed']);
        let result = new ToolResult(list(tool['content']).map(content));
        if (tool['structured'] !== undefined) {
            result = result.structured(text(tool['structured']));
        }
        return { tool: tool['failed'] === true ? result.failed() : result };
    }
    if (described['resource'] !== undefined) {
        return { resource: list(described['resource']).map(contents) };
    }
    const prompt = fields(described['prompt'], ['description', 'messages']);
    let prompted = new Prompted();
    if (prompt['description'] !== undefined) {
        prompted = prompted.description(text(prompt['description']));
    }
    for (const message of list(prompt['messages'])) {
        const { role, content: block } = fields(message, ['role', 'content']);
        prompted =
            text(role) === 'assistant'
                ? prompted.assistant(content(block))
                : prompted.user(content(block));
    }
    return { prompt: prompted };
}

/** What a message to write, or none, is answered as, and a refusal by its kind and its detail. */
function replied(wrote: () => string | undefined): unknown {
    try {
        return { reply: wrote() ?? null };
    } catch (error) {
        if (error instanceof McpError) {
            return { error: error.kind, detail: error.detail ?? null };
        }
        throw error;
    }
}

/** A step of a session, as a vector writes it. */
function stepped(step: Step): unknown {
    if (step.kind === 'reply') {
        return { reply: step.message() };
    }
    if (step.kind === 'cancelled') {
        return { cancelled: step.ticket };
    }
    return { ask: { ticket: step.ticket, ...question(step.ask(), step.wantsProgress) } };
}

/** What is asked, as a vector writes it, and whether its progress is told. */
function question(ask: Ask, progress: boolean): object {
    switch (ask.kind) {
        case 'tool':
            return { progress, tool: { name: ask.name, arguments: ask.arguments } };
        case 'resource':
            return { progress, resource: { uri: ask.uri } };
        default:
            return { progress, prompt: { name: ask.name, arguments: ask.arguments } };
    }
}

/** What the post of one request comes to, and what each step of its answer writes. */
function exchange(given: Fields): unknown {
    const built = server(given['server']);
    const mirrored = http.Mirrored.of(pairs(given['headers']));
    const opened = Exchange.open(built, mirrored, text(given['body']));
    if (opened.kind === 'passed') {
        return { passed: true };
    }
    if (opened.kind === 'reply') {
        return { status: opened.status, reply: opened.reply.message() };
    }
    const held = opened.exchange;
    const steps = list(given['steps']).map((step) => {
        const { answer: gave, progress } = fields(step, ['answer', 'progress']);
        if (gave !== undefined) {
            return replied(() => held.answer(built, outcome(gave)));
        }
        const told = fields(progress, ['progress', 'total', 'message']);
        const total = told['total'] === undefined ? undefined : number(told['total']);
        return replied(() =>
            held.progress(number(told['progress']), total, optional(told['message'])),
        );
    });
    return { ask: question(held.ask(), held.wantsProgress()), steps };
}

/** The headers `given` writes, each a pair. */
function pairs(given: unknown): (readonly [string, string])[] {
    return list(given).map((pair) => {
        const [name, value] = list(pair);
        return [text(name), text(value)] as const;
    });
}

/** A session run through its steps: what each is answered with. */
function session(given: Fields): unknown {
    const built = server(given['server']);
    let held = given['lines'] === true ? Session.onLines() : new Session();
    if (given['resumed'] !== undefined) {
        const resumed = fields(given['resumed'], ['revision', 'phase']);
        const phase = text(resumed['phase']);
        if (phase !== 'new' && phase !== 'greeted' && phase !== 'ready') {
            throw new TypeError(`no phase ${phase}`);
        }
        held = Session.resumed(revision(resumed['revision']), phase);
    }
    return list(given['steps']).map((step) => {
        const {
            receive,
            answer: answered,
            progress,
            list_changed: changed,
        } = fields(step, ['receive', 'answer', 'progress', 'list_changed']);
        if (receive !== undefined) {
            const steps = held.receive(built, text(receive)).map(stepped);
            return { steps, phase: held.phase(), pending: held.pending() };
        }
        if (answered !== undefined) {
            const { ticket, outcome: gave } = fields(answered, ['ticket', 'outcome']);
            return replied(() => held.answer(built, number(ticket), outcome(gave)));
        }
        if (progress !== undefined) {
            const told = fields(progress, ['ticket', 'progress', 'total', 'message']);
            const total = told['total'] === undefined ? undefined : number(told['total']);
            return replied(() =>
                held.progress(
                    number(told['ticket']),
                    number(told['progress']),
                    total,
                    optional(told['message']),
                ),
            );
        }
        const name = text(changed);
        if (name !== 'tools' && name !== 'resources' && name !== 'prompts') {
            throw new TypeError(`no list ${name}`);
        }
        return { reply: held.listChanged(built, name) ?? null };
    });
}

/** Nothing, for a server that is built: one that is not is refused as it is built. */
function refused(given: Fields): null {
    server(given['server']);
    return null;
}

/** The lines of an input, as it came: each a line, or its refusal and the reply that says so. */
function read(given: Fields): unknown {
    const lines = new stdio.Lines(limits({ bytes: given['bytes'] }));
    const all = list(given['chunks']).flatMap((chunk) => lines.feed(hexBytes(chunk)));
    const last = given['finish'] === true ? lines.finish() : undefined;
    return [...all, ...(last === undefined ? [] : [last])].map((line) =>
        typeof line === 'string' ? { line } : { error: line.kind, reply: stdio.refused(line) },
    );
}

/** What a gate takes a request as, or the kind of its refusal and the answer the gate gives it. */
function judge(given: Fields): unknown {
    const gate = new http.Gate(list(given['origins']).map(text), given['stateless'] === true);
    const headers = pairs(given['headers']);
    let entry: http.Entry;
    try {
        entry = gate.judge(text(given['method']), headers);
    } catch (error) {
        if (!(error instanceof McpError)) {
            throw error;
        }
        const answered = gate.refused(error);
        const allow = answered.headers.find(([name]) => name === 'Allow')?.[1].expose();
        return {
            refused: error.kind,
            status: answered.status,
            allow: allow ?? null,
            body: answered.body,
        };
    }
    if (entry.kind === 'exchange') {
        return { entry: entry.kind, session: null, stated: null, revision: null, resume: null };
    }
    const { named } = entry;
    return {
        entry: entry.kind,
        session: named.session()?.expose() ?? null,
        stated: named.stated() ?? null,
        revision: named.revision(),
        resume: entry.kind === 'listen' ? (entry.resume?.toString() ?? null) : null,
    };
}

/** A session's id, drawn from the bytes a vector chose or read from a text. */
function sessionId(given: Fields): string {
    const id =
        given['draw'] === undefined
            ? http.SessionId.read(text(given['read']))
            : http.SessionId.draw(drawing(text(given['draw'])));
    return id.expose();
}

/** A stream run through its steps: what each wrote, or its refusal. */
function stream(given: Fields): unknown {
    const within = limits(given['limits']);
    const held =
        given['state'] === undefined
            ? new http.Stream(number(given['number']), within)
            : http.Stream.restore(text(given['state']), within);
    return list(given['steps']).map((step) => {
        const {
            prime,
            event,
            replay,
            retry_ms: wait,
            expose,
        } = fields(step, ['prime', 'event', 'replay', 'retry_ms', 'expose']);
        try {
            if (prime !== undefined) {
                return { ok: held.prime(revision(prime)) ?? null };
            }
            if (event !== undefined) {
                return { ok: held.event(text(event)) };
            }
            if (replay !== undefined) {
                return { ok: held.replay(http.EventId.read(text(replay))) };
            }
            if (wait !== undefined) {
                return { ok: http.retry(number(wait)) };
            }
            if (expose !== true) {
                throw new TypeError('a step of a stream this runner does not know');
            }
            return { ok: held.expose() };
        } catch (error) {
            if (error instanceof McpError) {
                return { error: error.kind };
            }
            throw error;
        }
    });
}
