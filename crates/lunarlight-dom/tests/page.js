// A page small enough to read, for Node, which has events and no elements: an object whose
// functions make what the tests need of a browser. The file is one expression, which `eval` answers.
({
    // A press of a key as a browser sends one, with `fields` over what a press of nothing holds.
    keydown(fields) {
        const { altGraph, at, ...told } = fields;
        const event = new Event('keydown', { cancelable: true });
        const plain = {
            key: '',
            code: '',
            ctrlKey: false,
            altKey: false,
            shiftKey: false,
            metaKey: false,
            repeat: false,
            isComposing: false,
            keyCode: 0,
            timeStamp: at ?? 0,
        };
        for (const [name, value] of Object.entries({ ...plain, ...told })) {
            Object.defineProperty(event, name, { value });
        }
        event.getModifierState = (name) => name === 'AltGraph' && altGraph === true;
        return event;
    },
    // What events are sent to: an element with the members `fields` names.
    element(fields) {
        return Object.assign(new EventTarget(), fields);
    },
    // A window with a document of the elements whose ids are the words of `ids`. One after a `!` is
    // there and takes no focus. It keeps what was done to it in `done`, calls what waits for a time
    // by `later`, and what waits for it to draw by `drawn`.
    window({ ids, style }) {
        const done = [];
        const waiting = new Map();
        const document = {
            activeElement: null,
            getElementById: (id) => elements.get(id) ?? null,
            get body() {
                return this.getElementById('body');
            },
            get documentElement() {
                return this.getElementById('root');
            },
        };
        const element = (id, takes) => ({
            id,
            attributes: {},
            setAttribute(name, value) {
                this.attributes[name] = value;
            },
            removeAttribute(name) {
                delete this.attributes[name];
            },
            focus() {
                done.push(`focus ${id}`);
                document.activeElement = takes ? this : document.activeElement;
            },
            showModal() {
                done.push(`open ${id}`);
            },
        });
        const named = ids.split(' ').map((id) => [id.replace('!', ''), !id.startsWith('!')]);
        const elements = new Map(named.map(([id, takes]) => [id, element(id, takes)]));
        return Object.assign(new EventTarget(), {
            document,
            done,
            history: {
                pushState: (...given) => done.push(JSON.stringify(given)),
                replaceState: (...given) => done.push(`replace ${JSON.stringify(given)}`),
            },
            getComputedStyle: () => ({
                getPropertyValue: (name) => (name === 'direction' ? style : ''),
            }),
            setTimeout(then, after) {
                done.push(`wait ${after}`);
                waiting.set(7, then);
                return 7;
            },
            clearTimeout(handle) {
                done.push(`clear ${handle}`);
                waiting.delete(handle);
            },
            later: () => waiting.get(7)?.(),
            requestAnimationFrame(then) {
                done.push('frame');
                waiting.set(8, then);
                return 8;
            },
            cancelAnimationFrame(handle) {
                done.push(`cancel ${handle}`);
                waiting.delete(handle);
            },
            drawn: () => waiting.get(8)?.(16),
        });
    },
    // A window whose clipboard throws an error named `throws`, or takes the text where that is
    // empty, with one element, `field`. `clipboard` is `none` where the page has none, and `bare`
    // where it has one that is not written to. `takes` is whether the element takes the focus, and
    // `selects` whether there is a text of the page to select. It keeps what was done to it in
    // `done`.
    copier({ clipboard, throws, focused, gesture, tagName, type, value, takes, selects }) {
        const done = [];
        const root = { activeElement: null };
        const field = {
            tagName,
            type,
            value,
            focus() {
                done.push('focus');
                root.activeElement = takes === false ? null : this;
            },
            select: () => done.push('select'),
            getRootNode: () => root,
        };
        const kept = {
            async writeText(text) {
                done.push(`write ${text}`);
                if (this !== kept) {
                    throw new TypeError('Illegal invocation');
                }
                if (throws) {
                    throw new DOMException('refused', throws);
                }
            },
        };
        const clipboards = { none: undefined, bare: {} };
        const selection = {
            isCollapsed: true,
            selectAllChildren(node) {
                done.push(`contents ${node.tagName}`);
                this.isCollapsed = selects === false;
            },
        };
        return {
            done,
            field,
            document: { hasFocus: () => focused !== false },
            navigator: {
                clipboard: clipboard in clipboards ? clipboards[clipboard] : kept,
                userActivation: gesture === undefined ? undefined : { isActive: gesture },
            },
            getSelection: () => selection,
        };
    },
    // A storage that holds `kept`, an object of keys and their values. Where `throws` is given,
    // whatever it is asked throws an error of that name.
    storage({ kept, throws }) {
        const held = new Map(Object.entries(kept ?? {}));
        const asked = (then) => {
            if (throws) {
                throw new DOMException('refused', throws);
            }
            return then();
        };
        return {
            get length() {
                return asked(() => held.size);
            },
            key: (index) => asked(() => [...held.keys()][index] ?? null),
            getItem: (key) => asked(() => held.get(key) ?? null),
            setItem: (key, value) => asked(() => held.set(key, value)),
            removeItem: (key) => asked(() => held.delete(key)),
        };
    },
    // A window whose storages are `local` and `session`, none where either is not given, or which
    // throws an error named `refuses` as either is asked for.
    stored({ local, session, refuses }) {
        const asked = (storage) => {
            if (refuses) {
                throw new DOMException('refused', refuses);
            }
            return storage ?? null;
        };
        return {
            get localStorage() {
                return asked(local);
            },
            get sessionStorage() {
                return asked(session);
            },
        };
    },
})
