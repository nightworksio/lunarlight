import { Fault } from './thrown.ts';

/**
 * What the module answers where it made a credential: `{ json, secrets }`, its JSON, which names
 * each credential by its place, `{ "secret": n }`, and beside it the credentials, each its text, in
 * `secrets`. It is read by {@link opened} alone, so no type of a package names a credential it holds
 * as plain text.
 */
export type Holding = object;

/**
 * The fields of the JSON of `holding`, each credential it names read from beside it as its text, for
 * the caller to hold as its own type at once.
 *
 * @throws {Fault} where a place holds no text: the module's fault, never a credential of no text.
 */
export function opened(holding: Holding): Readonly<Record<string, unknown>> {
    const beside = Object(Reflect.get(holding, 'secrets')) as readonly unknown[];
    const fields = JSON.parse(String(Reflect.get(holding, 'json'))) as Record<string, unknown>;
    return Object.fromEntries(
        Object.entries(fields).map(([name, value]) => {
            const place: unknown =
                typeof value === 'object' && value !== null
                    ? Reflect.get(value, 'secret')
                    : undefined;
            if (place === undefined) {
                return [name, value];
            }
            const text = beside[Number(place)];
            if (typeof text !== 'string') {
                throw new Fault();
            }
            return [name, text];
        }),
    );
}
