// A module of the package's own making, which answers as the wasm module does, through the same
// interface, with the package's own engine behind it. The suite tests what the package hands a
// module with it, where no build of the module is.
import type { Options } from '../src/index.ts';
import { Own } from '../src/own.ts';
import type { Report } from '../src/report.ts';
import { VERSION } from '../src/wasm.ts';

/** An error as the module throws it: an `Error` with a `kind`. */
function failed(kind: string, message: string): Error {
    return Object.assign(new Error(message), { kind });
}

function answered(key: 'text' | 'value', result: unknown, report: Report): string {
    return JSON.stringify({ [key]: result, report: Object.fromEntries(report) });
}

class Redactor {
    readonly #own: Own;

    constructor(rules: string) {
        const options = JSON.parse(rules) as Options;
        if (options.marker !== undefined && typeof options.marker !== 'string') {
            throw failed('request', 'the request cannot be read, at line 1 column 12');
        }
        try {
            this.#own = new Own(options);
        } catch (error) {
            const { kind, message } = error as { kind: string; message: string };
            throw failed(kind, message);
        }
    }

    text(text: string): string {
        const report: Report = new Map();
        return answered('text', this.#own.text(text, report), report);
    }

    value(value: string): string {
        const report: Report = new Map();
        return answered('value', this.#own.value(JSON.parse(value), report), report);
    }

    stream(longestLine?: number): {
        push(piece: Uint8Array): Uint8Array;
        finish(): Uint8Array;
        report(): string;
    } {
        const stream = this.#own.stream(longestLine);
        return {
            push: (piece: Uint8Array): Uint8Array => stream.push(piece),
            finish: (): Uint8Array => stream.finish(),
            report: (): string => JSON.stringify(Object.fromEntries(stream.report)),
        };
    }
}

/** The module, carrying the redactor at `version`. */
export function fake(version: string = VERSION): {
    versions: () => string;
    Redactor: typeof Redactor;
} {
    return { versions: () => JSON.stringify({ redact: version }), Redactor };
}

export { failed };
