import { REDACTED } from './secret.ts';
/**
 * What stands in place of a credential that was taken out: the marker of the secret package, so a
 * scan for it finds what any component took out.
 */
export { REDACTED };
/**
 * Keeps a credential out of anything an operator is shown.
 *
 * A service that fails while authenticating says so with the credential in hand, and that sentence
 * becomes an error's detail, a condition and a notification. So the withholding happens at the one
 * place every such sentence passes through, rather than at each place that makes one.
 *
 * Two shapes arrive here, told apart by shape. A settings line is a name, a separator and a value,
 * and its name is one word with a value after it. A sentence has a colon in it because English
 * does, and reading the front of a sentence as a name is how a diagnosis loses its diagnosis. So
 * where there is a name to read, the name decides and withholding is the default; where there is
 * none, only the narrow rules that read as configuration wherever they appear fire.
 *
 * What a caller chooses is the marker, and the list a settings line is read against, never the
 * splitting: one line cannot be read as a setting in one place and as a sentence in another.
 */
export declare class Withholder {
    /** What is shown in place of a value. */
    readonly marker: string;
    /**
     * The rules, showing `marker` in place of a value, which is `[REDACTED]` where none is
     * given. Nothing where the marker is blank: a value replaced by nothing reads as a value
     * that was never there.
     */
    static of(): Withholder;
    static of(marker: string): Withholder | undefined;
    private constructor();
    /**
     * One line of prose as it is safe to show, with the marker words answering about names: the
     * door for text no allow-list can answer for.
     */
    withheld(line: string): string;
    /** Every line of `text`, each withheld where it carries a credential. */
    withheldText(text: string): string;
    /**
     * At most `most` characters of `said`, withheld before it is cut, so that a credential the cut
     * goes through is withheld whole: a URL's password is known by the `@` after it, which a cut
     * before it takes away. A character is a code point, as Rust counts one, of `said` read as its
     * UTF-8, half a character as U+FFFD. It throws a `RangeError` where `most` is no count: a whole
     * number, and not negative.
     *
     * A credential that starts inside the excerpt ends within a few hundred characters of it, so
     * four times as many, and 1024 at the least, are withheld before the cut. The cut is withheld
     * again: what reads as a sentence whole, such as `token: a b`, can read as a credential cut
     * short, and is withheld as one, which may make the excerpt longer.
     */
    excerpt(said: string, most: number): string;
    /**
     * One line as it is safe to show: a setting whose name is not vouched for keeps its name and
     * loses its value.
     *
     * The separator is whichever of `:` and `=` comes first, because either can appear inside the
     * other's value. What stands before it is a name only where it is one and what follows is a
     * value rather than a clause; a sentence is read for the credentials inside it instead.
     */
    withheldBy(given: string, vouchedFor: (name: string) => boolean): string;
    /**
     * A value with anything after its question mark withheld: an address is worth showing and the
     * key riding in its query string is not, and which parameter holds it cannot be told.
     */
    withoutQuery(value: string): string;
    /**
     * A value with every place a URL can carry a credential in withheld: the query, a fragment of
     * parameters, the login in front of each host, and a path segment that is a key.
     */
    withoutCredentials(value: string): string;
    /**
     * A value with a fragment of parameters withheld wholesale, as a query is: a sign-in hands its
     * token back to a page after the `#`. Only in an address, and only where the fragment holds a
     * parameter, since `#top` and `#/settings` are a place on a page.
     */
    private withoutFragment;
    /** The value with the login and the path keys of its addresses withheld. */
    private addressed;
    /**
     * The value with the login in front of every host in it withheld, whole: a token can be the
     * name. Every address and not only the first, since a value can be a list of them or carry one
     * inside another's path.
     */
    private withoutLogins;
    /**
     * The value with every path segment that is a key withheld: one after a segment that names a
     * credential, and one that is long and dense enough to read as a key on its own.
     */
    private withoutPathKeys;
    /**
     * Whether what stands after a separator is the front of the marker, left by an earlier pass:
     * text is withheld more than once, and a marker of several words must not be cut in half.
     */
    private alreadyWithheld;
    /**
     * A line of prose, with any credential in it withheld: a query wholesale, a login or a key in
     * an address, a header whose value is a credential with the rest of the line, and a field
     * written out mid-sentence. A line that needed nothing is returned as it came, and one that
     * did is rebuilt from its words.
     *
     * The rules for one word are applied in turn, each to what the one before it left, rather than
     * the first that matches answering alone: each shows the rest of the word as it was written,
     * and the rest can hold what another rule is for. In `https://ana:<password>@host/v1?apikey=`
     * the setting rule shows everything in front of its equals sign as a name, password and all.
     * So the address rules go first, the setting rule next, then each pair of the word, since the
     * setting rule reads only its first name, and the query and fragment rules last, which leaves
     * nothing for a second pass to take.
     */
    private withheldWithin;
    /**
     * One token that is a whole setting, `api_key=abc123` or `api_key:abc123`, withheld.
     *
     * The value starts at the first `:` or `=` whose name is secret, whichever of the two that is:
     * a key in base64 ends on `=`, and the colon after an address's scheme names nothing while an
     * equals sign further on does.
     */
    private joined;
    /**
     * A word of pairs, `a=1&token=<token>`, with the value of every pair whose name is secret
     * withheld: each piece between `&` or `;` is asked as a setting of its own.
     */
    private paired;
    /** One token carrying a query of parameters, with the query withheld wholesale. */
    private queried;
}
/** One line of prose as it is safe to show. See {@link Withholder.withheld}. */
export declare function withheld(line: string): string;
/** One line, where `vouchedFor` says which names keep their values. */
export declare function withheldBy(line: string, vouchedFor: (name: string) => boolean): string;
/** Every line of `text`, each withheld where it carries a credential. */
export declare function withheldText(text: string): string;
/** At most `most` characters of `said`, withheld before it is cut. See {@link Withholder.excerpt}. */
export declare function excerpt(said: string, most: number): string;
/** A value with anything after its question mark withheld. */
export declare function withoutQuery(value: string): string;
/** A value with every place a URL can carry a credential in withheld. */
export declare function withoutCredentials(value: string): string;
