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
    // there and takes no focus. It keeps what was done to it in `done`, and calls what waits for a
    // time by `later`.
    window({ ids, style }) {
        const done = [];
        const waiting = new Map();
        const document = { activeElement: null, getElementById: (id) => elements.get(id) ?? null };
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
            history: { pushState: (...given) => done.push(JSON.stringify(given)) },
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
        });
    },
})
