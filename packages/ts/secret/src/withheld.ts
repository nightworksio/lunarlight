import { counts, first, wellFormed } from '@nightworksio/lunarlight-bytes';

import { isSecret } from './names.ts';
import { REDACTED } from './secret.ts';

import {
    cut,
    hidesTheLine,
    loginEnds,
    namesAField,
    namesAKey,
    parts,
    readsAsKey,
    readsAsName,
    readsAsSetting,
    trimmed,
    words,
} from './login.ts';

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
export class Withholder {
    /** What is shown in place of a value. */
    readonly marker: string;

    /**
     * The rules, showing `marker` in place of a value, which is `[REDACTED]` where none is
     * given. Nothing where the marker is blank: a value replaced by nothing reads as a value
     * that was never there.
     */
    static of(): Withholder;
    static of(marker: string): Withholder | undefined;
    static of(marker: string = REDACTED): Withholder | undefined {
        return trimmed(marker) === '' ? undefined : new Withholder(marker);
    }

    private constructor(marker: string) {
        this.marker = marker;
    }

    /**
     * One line of prose as it is safe to show, with the marker words answering about names: the
     * door for text no allow-list can answer for.
     */
    withheld(line: string): string {
        return this.withheldBy(line, (name) => !isSecret(name));
    }

    /** Every line of `text`, each withheld where it carries a credential. */
    withheldText(text: string): string {
        return lines(text)
            .map((line) => this.withheld(line))
            .join('\n');
    }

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
    excerpt(said: string, most: number): string {
        const [count] = counts(most);
        const read = first(wellFormed(said), Math.max(4 * count, 1024));
        return this.withheldText(first(this.withheldText(read), count));
    }

    /**
     * One line as it is safe to show: a setting whose name is not vouched for keeps its name and
     * loses its value.
     *
     * The separator is whichever of `:` and `=` comes first, because either can appear inside the
     * other's value. What stands before it is a name only where it is one and what follows is a
     * value rather than a clause; a sentence is read for the credentials inside it instead.
     */
    withheldBy(given: string, vouchedFor: (name: string) => boolean): string {
        // A JWT is known by its shape wherever it stands, before the line is read for a name:
        // no list vouches for one.
        const line = given.replaceAll(JWT, () => this.marker);
        const at = line.search(/[:=]/);
        if (at < 0) {
            return line;
        }
        const [name, separator, value] = [line.slice(0, at), line.charAt(at), line.slice(at + 1)];
        // A name with nothing after it opens a block, and a value an earlier pass withheld has
        // nothing left to take.
        if (trimmed(value) === '' || this.alreadyWithheld(value)) {
            return line;
        }
        const named = trimmed(name);
        if (hidesTheLine(named)) {
            return `${name}${separator} ${this.marker}`;
        }
        if (!readsAsName(named) || !readsAsSetting(named, value) || vouchedFor(named)) {
            return this.withheldWithin(line);
        }
        return `${name}${separator} ${this.marker}`;
    }

    /**
     * A value with anything after its question mark withheld: an address is worth showing and the
     * key riding in its query string is not, and which parameter holds it cannot be told.
     */
    withoutQuery(value: string): string {
        const [address] = cut(value, '?') ?? [];
        return address === undefined ? value : `${address}?${this.marker}`;
    }

    /**
     * A value with every place a URL can carry a credential in withheld: the query, a fragment of
     * parameters, the login in front of each host, and a path segment that is a key.
     */
    withoutCredentials(value: string): string {
        return this.withoutFragment(this.withoutQuery(this.addressed(value)));
    }

    /**
     * A value with a fragment of parameters withheld wholesale, as a query is: a sign-in hands its
     * token back to a page after the `#`. Only in an address, and only where the fragment holds a
     * parameter, since `#top` and `#/settings` are a place on a page.
     */
    private withoutFragment(value: string): string {
        const [address, fragment] = cut(value, '#') ?? [];
        return address?.includes('://') && fragment?.includes('=')
            ? `${address}#${this.marker}`
            : value;
    }

    /** The value with the login and the path keys of its addresses withheld. */
    private addressed(value: string): string {
        return this.withoutPathKeys(this.withoutLogins(value));
    }

    /**
     * The value with the login in front of every host in it withheld, whole: a token can be the
     * name. Every address and not only the first, since a value can be a list of them or carry one
     * inside another's path.
     */
    private withoutLogins(value: string): string {
        let shown = '';
        let rest = value;
        for (let found = cut(rest, '://'); found !== undefined; found = cut(rest, '://')) {
            const [before, after] = found;
            const at = loginEnds(after);
            shown += `${before}://${at === undefined ? '' : this.marker}`;
            rest = at === undefined ? after : after.slice(at);
        }
        return shown + rest;
    }

    /**
     * The value with every path segment that is a key withheld: one after a segment that names a
     * credential, and one that is long and dense enough to read as a key on its own.
     */
    private withoutPathKeys(value: string): string {
        const address = parts(value);
        if (address === undefined) {
            return value;
        }
        let afterAName = false;
        const segments = address.path.split('/').map((segment) => {
            const named = namesAKey(segment);
            const keyed = (afterAName && !named) || readsAsKey(segment);
            afterAName = named;
            return keyed && segment !== '' && !this.alreadyWithheld(segment)
                ? this.marker
                : segment;
        });
        return `${address.scheme}://${address.authority}/${segments.join('/')}${address.tail}`;
    }

    /**
     * Whether what stands after a separator is the front of the marker, left by an earlier pass:
     * text is withheld more than once, and a marker of several words must not be cut in half.
     */
    private alreadyWithheld(value: string): boolean {
        return this.marker.startsWith(trimmed(value));
    }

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
    private withheldWithin(line: string): string {
        const safe: string[] = [];
        let redactNext = false;
        for (const token of words(line)) {
            if (redactNext) {
                redactNext = false;
                safe.push(this.alreadyWithheld(token) ? token : this.marker);
                continue;
            }
            const header = token.endsWith(':') ? token.slice(0, -1) : undefined;
            if (header !== undefined && hidesTheLine(header)) {
                safe.push(token, this.marker);
                break;
            }
            const addressed = this.addressed(token);
            const set = this.joined(addressed) ?? addressed;
            const paired = this.paired(set);
            const shown = this.withoutFragment(this.queried(paired) ?? paired);
            if (shown !== token) {
                safe.push(shown);
                continue;
            }
            // `api_key: abc123`, where what stands in front of the colon is a field's name and not
            // a sentence's word.
            redactNext = header !== undefined && isSecret(header) && namesAField(header);
            safe.push(token);
        }
        const rebuilt = safe.join(' ');
        return rebuilt.includes(this.marker) ? rebuilt : line;
    }

    /**
     * One token that is a whole setting, `api_key=abc123` or `api_key:abc123`, withheld.
     *
     * The value starts at the first `:` or `=` whose name is secret, whichever of the two that is:
     * a key in base64 ends on `=`, and the colon after an address's scheme names nothing while an
     * equals sign further on does.
     */
    private joined(token: string): string | undefined {
        const at = [token.indexOf(':'), token.indexOf('=')]
            .filter((found) => found >= 0)
            .sort((one, other) => one - other)
            .find((found) => isSecret(token.slice(0, found)));
        if (at === undefined) {
            return undefined;
        }
        const value = token.slice(at + 1);
        return value !== '' && !this.alreadyWithheld(value)
            ? `${token.slice(0, at + 1)}${this.marker}`
            : undefined;
    }

    /**
     * A word of pairs, `a=1&token=<token>`, with the value of every pair whose name is secret
     * withheld: each piece between `&` or `;` is asked as a setting of its own.
     */
    private paired(word: string): string {
        return word.replace(/[^&;]+/g, (pair) => this.joined(pair) ?? pair);
    }

    /** One token carrying a query of parameters, with the query withheld wholesale. */
    private queried(token: string): string | undefined {
        const [, query] = cut(token, '?') ?? [];
        return query?.includes('=') ? this.withoutQuery(token) : undefined;
    }
}

/**
 * The lines of `text` as Rust reads them: cut at each line feed, without a carriage return before
 * it, and with no line after a last line feed. A carriage return that ends the text is kept, since
 * no line feed follows it.
 */
function lines(text: string): string[] {
    const all = text.split('\n');
    // A split gives one piece at least.
    const last = String(all.pop());
    const ended = all.map((line) => (line.endsWith('\r') ? line.slice(0, -1) : line));
    return last === '' ? ended : [...ended, last];
}

/**
 * A JWT, withheld by its shape, where no base64url stands before it. A signed one is a header and
 * a payload in base64url, each a JSON object opening `{"`, as every JOSE library writes one, and so
 * starting `eyJ`, joined by dots to the signature after them. An encrypted one is such a header and
 * four parts after it, each after a dot: the encrypted key, which is empty where the key is agreed
 * beforehand (`dir`), the initialization vector, the ciphertext and the tag, none of which has a
 * shape of its own, so five parts are what tell it. Every base64url and dot after them is withheld
 * with them, so that nothing a token carries past them is left showing. A service that refuses a
 * bearer token says so with the token in its sentence, with no name in front of it.
 *
 * A header or payload whose JSON opens with white space, as `{ "` does, which encodes as `eyAi`, is
 * not matched: no JOSE library writes one, and a start widened to every encoding of `{` would take
 * in words of prose. Each start is read for at most five parts, so the time stays linear in the
 * text.
 */
const JWT =
    /(?<![A-Za-z0-9_-])eyJ[A-Za-z0-9_-]*\.(?:eyJ[A-Za-z0-9_-]*\.|[A-Za-z0-9_-]*\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-])[A-Za-z0-9_.-]*/g;

const standard = Withholder.of();

/** One line of prose as it is safe to show. See {@link Withholder.withheld}. */
export function withheld(line: string): string {
    return standard.withheld(line);
}

/** One line, where `vouchedFor` says which names keep their values. */
export function withheldBy(line: string, vouchedFor: (name: string) => boolean): string {
    return standard.withheldBy(line, vouchedFor);
}

/** Every line of `text`, each withheld where it carries a credential. */
export function withheldText(text: string): string {
    return standard.withheldText(text);
}

/** At most `most` characters of `said`, withheld before it is cut. See {@link Withholder.excerpt}. */
export function excerpt(said: string, most: number): string {
    return standard.excerpt(said, most);
}

/** A value with anything after its question mark withheld. */
export function withoutQuery(value: string): string {
    return standard.withoutQuery(value);
}

/** A value with every place a URL can carry a credential in withheld. */
export function withoutCredentials(value: string): string {
    return standard.withoutCredentials(value);
}
