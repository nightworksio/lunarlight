/**
 * Headers whose whole value is a credential, whatever it is written in. A scheme comes first and
 * the credential second, and a cookie line is a list of pairs, so the rest of the line goes.
 */
export declare const SECRET_HEADERS: ReadonlySet<string>;
/**
 * The shortest run that reads as a key where it stands as a path segment of its own: longer than
 * any word or version a path is built from, and shorter than the keys services put there.
 */
export declare const KEY_LENGTH = 20;
/**
 * The words of `text`, between runs of white space as Rust calls it, which is Unicode's: JavaScript's
 * `\s` also takes U+FEFF and leaves out U+0085, and a line has to be cut where the Rust crate cuts
 * it. Each character of it is one code unit, so a word is cut at each.
 */
export declare function words(text: string): string[];
/** Whether a name is a header whose whole value is a credential. */
export declare function hidesTheLine(name: string): boolean;
/**
 * Whether a run of text is written the way a setting is named: one word, of the characters names
 * are built from. A sentence is not made into a name by containing one.
 */
export declare function readsAsName(text: string): boolean;
/**
 * Whether a word reads as the name of a field rather than as a word in a sentence: it carries a
 * separator, it shouts, or it changes case within itself. The marker words are ordinary English,
 * and a clause that ends on one keeps its sentence.
 *
 * A letter after the first is one class, of what is a small letter and alphabetic both, so that a
 * long word takes no frame of the stack for each of its letters, which would run out. It is never
 * asked of an empty word: what it is asked of has read as a name, or as a secret one, first.
 */
export declare function namesAField(word: string): boolean;
/**
 * Whether a name and what follows it read as a setting rather than as the front of a sentence: a
 * name spelled like a field is one wherever it appears, and a name spelled like a word is one only
 * where what follows is one value and not a clause.
 */
export declare function readsAsSetting(name: string, value: string): boolean;
/** Whether a path segment names a credential, so the segment after it is that credential. */
export declare function namesAKey(segment: string): boolean;
/**
 * Where a URL carries a login in front of its host: what stands before `://`, the login, and the
 * rest from its `@` on. Read out of the authority alone, so an `@` in a path or a query is not
 * mistaken for one, and at the last `@` in it, which is the one every client splits on.
 */
export declare function login(value: string): [string, string, string] | undefined;
/**
 * Where the login ends in what follows an address's `://`: at the `@` that closes it, or nothing
 * where the address carries none.
 *
 * Where the authority holds no `@`, an authority of `<name>:<password>` followed in the same word
 * by an `@` is a password cut short by a `/`, `?` or `#` it should have encoded, and the login runs
 * to the last `@` in front of the host. An authority without a colon is a host
 * (`https://social.example/@ana`), one whose colon is followed only by digits is a host and its
 * port (`http://localhost:3000/@vite/client`), and one that opens on `[` is an IPv6 address.
 */
export declare function loginEnds(rest: string): number | undefined;
/** An address that has a path, in the pieces a path segment is withheld between. */
export interface Parts {
    /** What stands before `://`. */
    readonly scheme: string;
    /** The host, with any login and port. */
    readonly authority: string;
    /** The path, without the `/` it opens with. */
    readonly path: string;
    /** The query and the fragment, each with the character that opens it. */
    readonly tail: string;
}
/** The pieces of `value`, where it is an address with a path. */
export declare function parts(value: string): Parts | undefined;
/** Whether a path segment reads as a key: long, of letters and digits alone, and holding both. */
export declare function readsAsKey(segment: string): boolean;
