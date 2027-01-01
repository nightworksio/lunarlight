// The types of a plan in Python, dataclasses and `type` statements, as the Rust crate writes them.
// Every annotation is read late, and so is the value of a `type` statement, so a module imports the
// types it names only for a checker, and two types that name each other import nothing of each
// other when they run. A reader that resolves the annotations at run time hands the package's names
// over as the local ones: `typing.get_type_hints(Pet, localns=vars(package))`, where `package` is
// the module of `__init__.py`, which imports every type.

import { byBytes } from '@nightworksio/lunarlight-shared';
import type { Constant } from '@nightworksio/lunarlight-schema';

import { literal } from '../literal.ts';
import { span } from '../doc.ts';
import { isReserved } from '../reserved.ts';
import { Writer } from '../writer.ts';
import { type File, HEADER } from './file.ts';
import {
    type Fields,
    type Item,
    type Member,
    type Plan,
    type Planned,
    PYTHON_BUILT_INS,
    refers,
    whole,
} from './plan.ts';
import { Hidden } from './hidden.ts';
import { type Given, given } from './preset.ts';
import { reaches } from './secret.ts';

const UNSET = [
    'import enum as _enum',
    'import typing as _typing',
    '',
    '',
    'class _Unset(_enum.Enum):',
    '    """The value of a field that is left out, which no JSON value is."""',
    '',
    '    UNSET = _enum.auto()',
    '',
    '',
    '_UNSET: _typing.Final = _Unset.UNSET',
    '"""A field that is left out."""',
];

/** What the table of `_hidden.py` is said to be. */
const HIDDEN_DOC =
    'Where each type holds a secret, by the name of the type, which is its `__name__`: a tagged\n' +
    "union by its own name, and each of its variants by the variant's too.\n\n" +
    'A path is from a value of the type to a secret in it, each part after a `/`: a member by its\n' +
    'name, `*` any member and `*!a` any but `a`, `#` any item of a list and `#1` the second of a\n' +
    'tuple. `?kind=a` goes on where the member `kind` is `a`, and `?kind!a` where it is not.\n' +
    '`@Node` goes on with the paths of the type `Node`. A path of no part is the value itself. In\n' +
    'a name, `~0` to `~7` are `~/*?!#=@`.';

/** What of `_hidden.py` is the same whatever the types are: a copy of a value with no secret in it. */
const REDACTING = [
    'def _redacted(shape: str, value: object) -> _typing.Any:',
    '    """A copy of `value`, which is of the type named `shape`, to print: each secret is `[REDACTED]`.',
    '',
    '    Where a secret may be in a value and no path fits what the value is, all of it is',
    '    `[REDACTED]`. What no type names, as an unknown member, is copied as it is. A `shape` that',
    '    `_HIDDEN` has no paths of is a `KeyError`.',
    '    """',
    '    return _copy(value, _paths(shape))',
    '',
    '',
    'def _paths(shape: str) -> list[list[str]]:',
    '    return [path.split("/")[1:] for path in _HIDDEN[shape]]',
    '',
    '',
    'def _copy(value: object, paths: list[list[str]]) -> _typing.Any:',
    '    found: list[list[str]] = []',
    '    named: set[str] = set()',
    '    while paths:',
    '        path = paths.pop()',
    '        if not path:',
    '            return "[REDACTED]"',
    '        part = path[0]',
    '        if part.startswith("@"):',
    '            if part not in named:',
    '                named.add(part)',
    '                paths += _paths(part[1:])',
    '        elif part.startswith("?"):',
    '            if value is not None and _told(value, part[1:]):',
    '                paths.append(path[1:])',
    '        else:',
    '            found.append(path)',
    '    items = [path for path in found if path[0].startswith("#")]',
    '    if isinstance(value, dict) and (not found or len(items) < len(found)):',
    '        return {',
    '            key: _copy(held, [path[1:] for path in found if _names(path[0], _part(key))])',
    '            for key, held in value.items()',
    '        }',
    '    if isinstance(value, (list, tuple)) and (not found or items):',
    '        return [',
    '            _copy(held, [path[1:] for path in items if path[0] in ("#", f"#{at}")])',
    '            for at, held in enumerate(value)',
    '        ]',
    '    return "[REDACTED]" if found and value is not None else value',
    '',
    '',
    'def _names(part: str, name: str) -> bool:',
    '    if part.startswith("*"):',
    '        return name not in part.split("!")[1:]',
    '    return part == name',
    '',
    '',
    'def _told(value: object, asked: str) -> bool:',
    '    tag, *others = asked.split("!")',
    '    tag, *wanted = tag.split("=")',
    '    held = value if isinstance(value, dict) else {}',
    '    said = [_part(one) for name, one in held.items() if _part(name) == tag]',
    '    return said == wanted if wanted else not said or said[0] not in others',
    '',
    '',
    'def _part(name: object) -> str:',
    '    return str(name).translate(_ESCAPED)',
    '',
    '',
    '_ESCAPED: _typing.Final = {ord(one): f"~{at}" for at, one in enumerate("~/*?!#=@")}',
];

/**
 * The files of `plan`: a module for each type, `__init__.py`, and `_unset.py` where needed. As
 * `shapes`, each object is the type of the dict `json.loads` makes of it, and where one holds a
 * secret, `_hidden.py` says where, since a dict prints it.
 */
export function pythonFiles(plan: Plan, shapes: boolean): File[] {
    const files: File[] = [];
    let unset = false;
    const hidden = shapes && plan.secret ? new Hidden(plan) : undefined;
    for (const item of plan.items) {
        const [text, wanted] = written(item, shapes, hidden);
        unset ||= wanted;
        files.push({ path: `${item.stem}.py`, text });
    }
    if (unset) {
        const writer = new Writer('python');
        writer.comment(HEADER);
        writer.blank();
        for (const line of UNSET) {
            writer.line(line);
        }
        files.push({ path: '_unset.py', text: writer.text });
    }
    if (hidden !== undefined) {
        files.push({ path: '_hidden.py', text: table(plan, hidden) });
    }
    files.push({ path: '__init__.py', text: init(plan, unset, hidden !== undefined) });
    return files;
}

/** `__init__.py`, of every type of `plan`, which has one at least. */
function init(plan: Plan, unset: boolean, hidden: boolean): string {
    const writer = new Writer('python');
    writer.comment(HEADER);
    const items = [...plan.items].sort((one, other) => byBytes(one.stem, other.stem));
    writer.blank();
    if (unset) {
        writer.line('from ._unset import _UNSET as _UNSET');
        writer.line('from ._unset import _Unset as _Unset');
    }
    if (hidden) {
        writer.line('from ._hidden import _HIDDEN as _HIDDEN');
        writer.line('from ._hidden import _redacted as _redacted');
    }
    for (const item of items) {
        writer.line(`from .${item.stem} import ${item.name} as ${item.name}`);
    }
    return writer.text;
}

/** `_hidden.py`: where each type of `plan` holds a secret, and what answers a copy without one. */
function table(plan: Plan, hidden: Hidden): string {
    const writer = new Writer('python');
    writer.comment(HEADER);
    writer.blank();
    writer.line('from __future__ import annotations');
    writer.blank();
    writer.line('import types as _types');
    writer.line('import typing as _typing');
    writer.line('from collections import abc as _abc');
    writer.blank();
    writer.open(
        '_HIDDEN: _typing.Final[_abc.Mapping[str, frozenset[str]]] = _types.MappingProxyType(',
    );
    writer.open('{');
    const items = [...plan.items].sort((one, other) => byBytes(one.name, other.name));
    for (const item of items) {
        const paths = hidden.of(item);
        if (paths.length === 0) {
            writer.line(`${quoted(item.name)}: frozenset(),`);
            continue;
        }
        writer.open(`${quoted(item.name)}: frozenset(`);
        writer.open('{');
        for (const path of paths) {
            writer.line(`${quoted(path)},`);
        }
        writer.close('}');
        writer.close('),');
    }
    writer.close('}');
    writer.close(')');
    writer.doc(HIDDEN_DOC);
    writer.blank();
    writer.blank();
    for (const line of REDACTING) {
        writer.line(line);
    }
    return writer.text;
}

/** The doc of `item`, a shape, and what of it is not to be printed where it holds a secret. */
function warned(item: Item, hidden: Hidden): string | undefined {
    if (hidden.of(item).length === 0) {
        return item.doc;
    }
    const copy = span(`_redacted(${quoted(item.name)}, value)`);
    const { body } = item;
    let said = `It holds a secret, and prints whole: print ${copy} of it.`;
    if (item.secret !== true && (body.kind === 'struct' || body.kind === 'variant')) {
        const { fields, rest } = body.fields;
        const held = fields
            .filter(({ type }) => hidden.within(type).length > 0)
            .map(({ json }) => span(json));
        if (rest.kind === 'typed' && hidden.within(rest.type).length > 0) {
            held.push('every member not named here');
        }
        said =
            `It holds a secret, and a dict prints whole: print ${copy} of it, or leave out ` +
            `${held.join(', ')}.`;
    }
    return item.doc === undefined ? said : `${item.doc}\n\n${said}`;
}

function written(own: Item, shapes: boolean, hidden: Hidden | undefined): [string, boolean] {
    const item = hidden === undefined ? own : { ...own, doc: warned(own, hidden) };
    const body = new Writer('python');
    const name = item.name;
    let unset = false;
    let dataclass = false;
    const shape = item.body;
    switch (shape.kind) {
        case 'struct':
            if (shapes) {
                typedDict(body, item, undefined, shape.fields);
                break;
            }
            dataclass = true;
            unset = classOf(body, item, undefined, shape.fields);
            break;
        case 'variant':
            if (shapes) {
                typedDict(body, item, [shape.tag, shape.value], shape.fields);
                break;
            }
            dataclass = true;
            unset = classOf(body, item, [shape.member, shape.tag, shape.value], shape.fields);
            break;
        case 'tagged': {
            const items = shape.variants.map((choice) => choice.item);
            if (shape.other !== undefined) {
                items.push(shape.other);
            }
            const options = items.map((one) => one.name);
            body.line(`type ${name} = ${options.join(' | ')}`);
            documented(body, item);
            break;
        }
        case 'untagged': {
            const options = shape.options.map((option) => typed(option));
            body.line(`type ${name} = ${options.join(' | ')}`);
            documented(body, item);
            break;
        }
        case 'words': {
            const values = shape.words.map((word) => quoted(word.value));
            const other = item.open === true ? ' | str' : '';
            body.line(`type ${name} = _typing.Literal[${values.join(', ')}]${other}`);
            documented(body, item);
            break;
        }
        case 'alias':
            body.line(`type ${name} = ${typed(shape.type)}`);
            documented(body, item);
            break;
        case 'unrecognised':
            if (shapes) {
                const text = shape.tag === undefined ? ' | str' : '';
                body.line(`type ${name} = dict[str, _typing.Any]${text}`);
                documented(body, item);
                break;
            }
            dataclass = true;
            body.line('@_dataclasses.dataclass(kw_only=True)');
            body.open(`class ${name}:`);
            documented(body, item);
            body.blank();
            body.line(unrecognised(shape.tag, shape.known, item.secret === true));
            break;
    }
    const text = body.text;
    const named: Item[] = [];
    refers(item.body, named);
    const imported = [...new Set(named.filter((other) => other !== own))].sort((one, other) =>
        byBytes(one.stem, other.stem),
    );
    const typing = imported.length > 0 || text.includes('_typing.');
    const writer = new Writer('python');
    writer.comment(HEADER);
    writer.blank();
    writer.line('from __future__ import annotations');
    if (dataclass || typing) {
        writer.blank();
    }
    if (dataclass) {
        writer.line('import dataclasses as _dataclasses');
    }
    if (typing) {
        writer.line('import typing as _typing');
    }
    if (unset) {
        writer.blank();
        writer.line('from ._unset import _UNSET, _Unset');
    }
    if (imported.length > 0) {
        writer.blank();
        // Only empty lines follow the block, and an empty line is at no depth.
        writer.open('if _typing.TYPE_CHECKING:');
        for (const other of imported) {
            writer.line(`from .${other.stem} import ${other.name}`);
        }
    }
    writer.blank();
    writer.blank();
    return [writer.text + text, unset];
}

function documented(writer: Writer, item: Item): void {
    if (item.doc !== undefined) {
        writer.doc(item.doc);
    }
}

function classOf(
    writer: Writer,
    item: Item,
    tag: readonly [string, string, string] | undefined,
    fields: Fields,
): boolean {
    writer.line('@_dataclasses.dataclass(kw_only=True)');
    writer.open(`class ${item.name}:`);
    // A struct of no field is closed or open: an object of a typed rest alone is a map.
    headOf(writer, item, tag !== undefined || fields.fields.length > 0);
    if (tag !== undefined) {
        writer.line(tagLine(tag, item.secret === true));
    }
    for (const field of fields.fields) {
        writer.line(fieldLine(field, item.secret === true));
        if (field.doc !== undefined) {
            writer.doc(field.doc);
        }
    }
    if (fields.rest.kind === 'typed') {
        const value = typed(fields.rest.type);
        const hidden = item.secret === true || reaches(fields.rest.type) ? `, ${HIDDEN}` : '';
        const made = `_dataclasses.field(default_factory=dict${hidden}, metadata={"rest": True})`;
        writer.line(`${fields.rest.name}: dict[str, ${value}] = ${made}`);
    }
    return fields.fields.some((field) => !field.required && given(field) === undefined);
}

/**
 * The head of the class of `item`, which has `members` or none: its doc, set apart from the
 * members, or `pass` where it has neither, as a class's body is never empty.
 */
function headOf(writer: Writer, item: Item, members: boolean): void {
    if (item.doc !== undefined) {
        writer.doc(item.doc);
        if (members) {
            writer.blank();
        }
    } else if (!members) {
        writer.line('pass');
    }
}

/**
 * The member of a tag, written `member` and `json` in the JSON, whose value is `value`: a literal
 * that defaults to its value, so the class is made without it, and that is `hidden` as the rest of
 * its class is.
 */
function tagLine(
    [member, json, value]: readonly [string, string, string],
    hidden: boolean,
): string {
    const said = quoted(value);
    const options = [
        ...(hidden ? [HIDDEN] : []),
        ...(member === json ? [] : [`metadata=${metadata(json)}`]),
    ];
    const fallback =
        options.length === 0 ? said : `_dataclasses.field(default=${said}, ${options.join(', ')})`;
    return `${member}: _typing.Literal[${said}] = ${fallback}`;
}

/** What keeps a field out of what its class prints. */
const HIDDEN = 'repr=False';

/**
 * The member of `field`: one that may be left out defaults to what its schema says, or to `_UNSET`,
 * which tells it apart from a `None` that is written; one the language names otherwise keeps its
 * JSON's name beside it, and one that holds a secret anywhere, or whose class is written in place in
 * a `secret`, is no part of what its class prints: nothing holds the value to its type, so what a
 * class would leave out of itself may be there as it is.
 */
function fieldLine(field: Member, secret: boolean): string {
    const said = given(field);
    const unset = !field.required && said === undefined;
    const lead = `${field.name}: ${typed(field.type)}${unset ? ' | _Unset' : ''}`;
    const options = [
        ...(secret || reaches(field.type) ? [HIDDEN] : []),
        ...(field.json === field.name ? [] : [`metadata=${metadata(field.json)}`]),
    ];
    if (said?.kind === 'list' || said?.kind === 'map') {
        options.unshift(`default_factory=${said.kind === 'list' ? 'list' : 'dict'}`);
    } else if (!field.required) {
        const fallback = said === undefined ? '_UNSET' : presetOf(said);
        if (options.length === 0) {
            return `${lead} = ${fallback}`;
        }
        options.unshift(`default=${fallback}`);
    }
    return options.length === 0 ? lead : `${lead} = _dataclasses.field(${options.join(', ')})`;
}

/** The constant a field is where it is left out, as Python writes it. */
function presetOf(said: Exclude<Given, { kind: 'list' | 'map' }>): string {
    switch (said.kind) {
        case 'null':
            return 'None';
        case 'boolean':
            return said.value ? 'True' : 'False';
        case 'integer':
        case 'number':
            return said.written;
        case 'string':
            return quoted(said.text);
        case 'word':
            return quoted(said.word.value);
    }
}

/**
 * Writes the type of the dict `json.loads` makes of `fields`, its `tag` and that one's value first
 * where it is a variant's: a class of `TypedDict`, or, where a class can hold no member of a name,
 * the call that makes one, whose types are texts, as it runs before what they name is there. A
 * member the schema allows and does not name is no part of it.
 */
function typedDict(
    writer: Writer,
    item: Item,
    tag: readonly [string, string] | undefined,
    { fields }: Fields,
): void {
    const members = fields.map(({ json, type, required, doc }) => ({
        name: json,
        type: required ? typed(type) : `_typing.NotRequired[${typed(type)}]`,
        doc,
    }));
    if (tag !== undefined) {
        const type = `_typing.Literal[${quoted(tag[1])}]`;
        members.unshift({ name: tag[0], type, doc: undefined });
    }
    const named: Item[] = [];
    refers(item.body, named);
    const hidden = new Set([...PYTHON_BUILT_INS, ...named.map(({ name }) => name)]);
    if (members.every(({ name }) => !hidden.has(name) && memberName(name))) {
        writer.open(`class ${item.name}(_typing.TypedDict):`);
        headOf(writer, item, members.length > 0);
        for (const { name, type, doc } of members) {
            writer.line(`${name}: ${type}`);
            if (doc !== undefined) {
                writer.doc(doc);
            }
        }
        return;
    }
    writer.open(`${item.name} = _typing.TypedDict(`);
    writer.line(`${quoted(item.name)},`);
    writer.open('{');
    for (const { name, type, doc } of members) {
        if (doc !== undefined) {
            writer.comment(doc);
        }
        writer.line(`${quoted(name)}: ${quoted(type)},`);
    }
    writer.close('},');
    writer.close(')');
    documented(writer, item);
}

/**
 * Whether a class can hold a member `name`: an identifier no keyword is, and with no two `_` before
 * it, which Python takes for the class's own and writes otherwise.
 */
function memberName(name: string): boolean {
    return (
        /^[A-Za-z_]\w*$/u.test(name) &&
        !name.startsWith('__') &&
        !isReserved('python', name, 'member')
    );
}

/**
 * The field of a value whose `tag`, or whose own key where that is not given, is none of `known`. It is
 * left out of what its class prints where it is a `secret`.
 */
function unrecognised(tag: string | undefined, known: readonly string[], secret: boolean): string {
    const [other, meta] = tag === undefined ? [' | str', ''] : ['', `, "tag": ${quoted(tag)}`];
    const values = known.map((value) => quoted(value)).join(', ');
    const hidden = secret ? `${HIDDEN}, ` : '';
    const field = `_dataclasses.field(${hidden}metadata={"known": [${values}]${meta}})`;
    return `value: dict[str, _typing.Any]${other} = ${field}`;
}

function metadata(json: string): string {
    return `{"json": ${quoted(json)}}`;
}

/** `planned` as a Python annotation. */
function typed(planned: Planned): string {
    switch (planned.kind) {
        case 'any':
            return '_typing.Any';
        case 'null':
            return 'None';
        case 'boolean':
            return 'bool';
        case 'integer':
            return 'int';
        case 'number':
            return 'float';
        case 'string':
            return 'str';
        case 'constants':
            return constants(planned.values);
        case 'list':
            return `list[${typed(planned.item)}]`;
        case 'tuple':
            // A schema's tuple has an element at least, which `prefixItems` says.
            return `tuple[${planned.items.map((item) => typed(item)).join(', ')}]`;
        case 'map':
            return `dict[str, ${typed(planned.value)}]`;
        case 'nullable':
            return `${typed(planned.inner)} | None`;
        case 'secret':
            return typed(planned.inner);
        case 'item':
            return planned.item.name;
    }
}

/**
 * A closed set of `values`: the strings, booleans and whole numbers in a `Literal`, which takes no
 * other number, then `float` where another is among them, and `None` where `null` is.
 */
function constants(values: readonly Constant[]): string {
    const literals: string[] = [];
    let float = false;
    let none = false;
    for (const value of values) {
        switch (value.kind) {
            case 'null':
                none = true;
                break;
            case 'bool':
                literals.push(value.value ? 'True' : 'False');
                break;
            case 'number':
                if (whole(value.written)) {
                    literals.push(value.written);
                } else {
                    float = true;
                }
                break;
            case 'string':
                literals.push(quoted(value.text));
                break;
        }
    }
    const parts: string[] = [];
    if (literals.length > 0) {
        parts.push(`_typing.Literal[${literals.join(', ')}]`);
    }
    if (float) {
        parts.push('float');
    }
    if (none) {
        parts.push('None');
    }
    return parts.join(' | ');
}

/** `text` as a Python string literal, in double quotes as Black writes one. */
function quoted(text: string): string {
    return literal('python', text);
}
