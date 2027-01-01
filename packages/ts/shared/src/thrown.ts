// What was caught, held to the class a reader takes it for.

/** A class of what may be thrown, its constructor private or not. */
export interface Thrown<E> {
    readonly prototype: E;
    [Symbol.hasInstance](value: unknown): boolean;
}

/**
 * `error`, which was caught, as the `kind` it is, and thrown again where it is none.
 *
 * A call that refuses with one class alone still throws whatever its host does, and a mistake in it
 * a `TypeError`. Read as a refusal, either is answered as one of no kind, and what went wrong is
 * lost; thrown again, it reaches whoever can say so.
 */
export function thrownAs<E>(error: unknown, kind: Thrown<E>): E {
    if (!(error instanceof kind)) {
        throw error;
    }
    // `kind` made it, which a class whose constructor may be private cannot say by its type.
    return error as E;
}
