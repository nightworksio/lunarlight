// Leaving a page that holds a text that is not saved.

/**
 * How a person leaves.
 *
 * - `link`: by a link or a button within the application, which has not gone yet.
 * - `back`: by the browser's back or forward, which tells the page (`popstate`) once it has gone.
 * - `close`: by closing the tab, loading the page again or going to another site (`beforeunload`).
 */
export type Way = 'link' | 'back' | 'close';

/** Every way. */
export const WAYS: readonly Way[] = ['link', 'back', 'close'];

/**
 * What becomes of leaving.
 *
 * - `go`: nothing would be lost.
 * - `stay`: the person is kept here. `back` is whether the browser went already, and is to be sent
 *   back to this page before anything else. `ask` is whether the application is to ask, in its own
 *   dialog and words; it is not where it is asking already.
 * - `browser`: the browser is to ask, by its own dialog and in its own words.
 */
export type Leave =
    | { readonly name: 'go' }
    | { readonly name: 'stay'; readonly back: boolean; readonly ask: boolean }
    | { readonly name: 'browser' };

/**
 * One guard over every way out of a page, by what on it is not saved.
 *
 * As a tab closes a page may only have the browser ask, which shows words of its own, and only where
 * the person did something on the page. On a phone it is often not told at all. So a text that must
 * not be lost is kept as a draft when the page is hidden (`visibilitychange`), and this is a courtesy
 * over that.
 */
export class Leaving {
    readonly #unsaved = new Set<string>();
    #asked: Way | undefined;

    /**
     * Whether anything is not saved. A page listens to the closing of its tab only while this is so,
     * since a browser keeps a page that listens out of the cache that makes going back to it instant.
     */
    get isUnsaved(): boolean {
        return this.#unsaved.size > 0;
    }

    /** What `part` holds is not saved. */
    changed(part: string): void {
        this.#unsaved.add(part);
    }

    /** What `part` holds is saved, or is as it was. */
    saved(part: string): void {
        this.#unsaved.delete(part);
    }

    /**
     * The person is leaving by `way`.
     *
     * A question that was asked stays so until it is {@link answered}, though all is saved
     * meanwhile: the dialog is still open, and whoever answers it goes the way they were going. To
     * leave without being asked ends it, as the page the dialog was on is gone.
     */
    leave(way: Way): Leave {
        if (!this.isUnsaved) {
            this.#asked = undefined;
            return { name: 'go' };
        }
        if (way === 'close') {
            return { name: 'browser' };
        }
        const ask = this.#asked === undefined;
        this.#asked ??= way;
        return { name: 'stay', back: way === 'back', ask };
    }

    /**
     * The person answered the application's own dialog: `leave` is whether they give up what is not
     * saved. Answers the way to go now, the one they were asked about, where they do.
     */
    answered(leave: boolean): Way | undefined {
        const way = this.#asked;
        this.#asked = undefined;
        if (!leave || way === undefined) {
            return undefined;
        }
        this.#unsaved.clear();
        return way;
    }
}
