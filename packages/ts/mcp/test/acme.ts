// The server and the messages the tests of a session share: the server the vectors of
// `vectors/mcp/session/` describe, and a request as a client writes one.
import {
    Asked,
    Limits,
    McpError,
    type Reason,
    Reply,
    type Revision,
    Server,
    Session,
    type Step,
} from '../src/index.ts';

/** A schema that takes any object. */
export const OBJECT = '{"type":"object"}';

/** The server of the vectors: three tools, a resource, a template and a prompt, on pages of two. */
export function acme(limits: Limits = new Limits().page(2).pending(2).batch(3).uri(16)): Server {
    return new Server({ name: 'acme', version: '1.0.0', title: 'Acme' }, limits)
        .tool({
            name: 'add',
            input: '{"type":"object","properties":{"a":{"type":"integer"}},"required":["a"]}',
            output: '{"type":"object","required":["sum"]}',
            title: 'Add',
            description: 'Adds.',
        })
        .tool({ name: 'echo', input: OBJECT })
        .tool({ name: 'third', input: OBJECT })
        .resource({
            uri: 'file:///a',
            name: 'a',
            title: 'A',
            description: 'First.',
            mime: 'text/plain',
        })
        .template({ uri: 'file:///{p}', name: 'files' })
        .prompt({
            name: 'review',
            title: 'Review',
            description: 'Reviews.',
            arguments: [{ name: 'code', description: 'Code.', required: true }, { name: 'style' }],
        });
}

/** The request `method` of the id `id`, written as JSON, with `params` as they are written. */
export function request(id: string, method: string, params?: string): string {
    const rest = params === undefined ? '' : `,"params":${params}`;
    return `{"jsonrpc":"2.0","id":${id},"method":"${method}"${rest}}`;
}

/** The notification `method`, with `params` as they are written. */
export function notice(method: string, params?: string): string {
    const rest = params === undefined ? '' : `,"params":${params}`;
    return `{"jsonrpc":"2.0","method":"${method}"${rest}}`;
}

/** The reply to the request `id` with `result`, as a session writes it. */
export function result(id: string, written: string): string {
    return `{"jsonrpc":"2.0","result":${written},"id":${id}}`;
}

/** The reply that refuses the request `id` with `code` and `message`. */
export function failure(id: string, code: number, message: string, data = ''): string {
    return `{"jsonrpc":"2.0","error":{"code":${String(code)},"message":"${message}"${data}},"id":${id}}`;
}

/** The request `id` refused as no request. */
export function invalidRequest(id: string): string {
    return failure(id, -32_600, 'Invalid Request');
}

/** The request `id` refused for its params. */
export function invalidParams(id: string): string {
    return failure(id, -32_602, 'Invalid params');
}

/** An `initialize` asking for `revision`. */
export function hello(revision: string, id = '0'): string {
    const client = '"capabilities":{},"clientInfo":{"name":"c","version":"1"}';
    return request(id, 'initialize', `{"protocolVersion":"${revision}",${client}}`);
}

/** A session that is ready, speaking `revision`. */
export function ready(revision: Revision = '2025-11-25'): Session {
    return Session.resumed(revision, 'ready');
}

/** Each step as a test compares it: a reply's message, a question, or a cancellation. */
export function shown(steps: readonly Step[]): unknown[] {
    return steps.map((step) => {
        if (step instanceof Reply) {
            return step.message();
        }
        if (step instanceof Asked) {
            return { ticket: step.ticket, progress: step.wantsProgress, ask: step.ask() };
        }
        return { cancelled: step.ticket };
    });
}

/** What `session` writes for `message`, where it writes one message and asks nothing. */
export function said(session: Session, server: Server, message: string): unknown {
    const steps = shown(session.receive(server, message));
    return steps.length === 1 ? steps[0] : steps;
}

/** The reason and the detail `act` is refused with. */
export function refusal(act: () => unknown): [Reason, string | undefined] {
    try {
        act();
    } catch (error) {
        if (error instanceof McpError) {
            return [error.kind, error.detail];
        }
        throw error;
    }
    throw new Error('it was not refused');
}
