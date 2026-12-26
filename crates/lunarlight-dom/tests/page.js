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
})
