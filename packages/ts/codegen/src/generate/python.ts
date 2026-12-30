// The types of a plan in Python, dataclasses and `type` statements, as the Rust crate writes them.
// Every annotation is read late, and so is the value of a `type` statement, so a module imports the
// types it names only for a checker, and two types that name each other import nothing of each
// other when they run. A reader that resolves the annotations at run time hands the package's names
// over as the local ones: `typing.get_type_hints(Pet, localns=vars(package))`, where `package` is
// the module of `__init__.py`, which imports every type.

import { byBytes } from '@nightworksio/lunarlight-shared';
import type { Constant } from '@nightworksio/lunarlight-schema';

import { literal } from '../literal.ts';
import { Writer } from '../writer.ts';
import { type File, HEADER } from './file.ts';
import {
    type Fields,
    type Item,
    type Member,
    type Plan,
    type Planned,
    refers,
    whole,
} from './plan.ts';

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

/** The files of `plan`: a module for each type, `__init__.py`, and `_unset.py` where needed. */
export function pythonFiles(plan: Plan): File[] {
    const files: File[] = [];
    let unset = false;
    for (const item of plan.items) {
        const [text, wanted] = written(item);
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
    files.push({ path: '__init__.py', text: init(plan, unset) });
    return files;
}

/** `__init__.py`, of every type of `plan`, which has one at least. */
function init(plan: Plan, unset: boolean): string {
    const writer = new Writer('python');
    writer.comment(HEADER);
    const items = [...plan.items].sort((one, other) => byBytes(one.stem, other.stem));
    writer.blank();
    if (unset) {
        writer.line('from ._unset import _UNSET as _UNSET');
        writer.line('from ._unset import _Unset as _Unset');
    }
    for (const item of items) {
        writer.line(`from .${item.stem} import ${item.name} as ${item.name}`);
    }
    return writer.text;
}

function written(item: Item): [string, boolean] {
    const body = new Writer('python');
    const name = item.name;
    let unset = false;
    let dataclass = false;
    const shape = item.body;
    switch (shape.kind) {
        case 'struct':
            dataclass = true;
            unset = classOf(body, item, undefined, shape.fields);
            break;
        case 'variant':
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
            dataclass = true;
            body.line('@_dataclasses.dataclass(kw_only=True)');
            body.open(`class ${name}:`);
            documented(body, item);
            body.blank();
            body.line(unrecognised(shape.tag, shape.known));
            break;
    }
    const text = body.text;
    const named: Item[] = [];
    refers(item.body, named);
    const imported = [...new Set(named.filter((other) => other !== item))].sort((one, other) =>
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
        writer.line(tagLine(tag));
    }
    for (const field of fields.fields) {
        writer.line(fieldLine(field));
        if (field.doc !== undefined) {
            writer.doc(field.doc);
        }
    }
    if (fields.rest.kind === 'typed') {
        const value = typed(fields.rest.type);
        const made = '_dataclasses.field(default_factory=dict, metadata={"rest": True})';
        writer.line(`${fields.rest.name}: dict[str, ${value}] = ${made}`);
    }
    return fields.fields.some((field) => !field.required);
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
 * that defaults to its value, so the class is made without it.
 */
function tagLine([member, json, value]: readonly [string, string, string]): string {
    const said = quoted(value);
    const fallback =
        member === json ? said : `_dataclasses.field(default=${said}, metadata=${metadata(json)})`;
    return `${member}: _typing.Literal[${said}] = ${fallback}`;
}

/**
 * The member of `field`: one that may be left out defaults to `_UNSET`, which tells it apart from a
 * `None` that is written, and one the language names otherwise keeps its JSON's name beside it.
 */
function fieldLine(field: Member): string {
    const said = typed(field.type);
    const renamed = field.json !== field.name;
    const meta = metadata(field.json);
    if (field.required) {
        return renamed
            ? `${field.name}: ${said} = _dataclasses.field(metadata=${meta})`
            : `${field.name}: ${said}`;
    }
    const left = `_dataclasses.field(default=_UNSET, metadata=${meta})`;
    return `${field.name}: ${said} | _Unset = ${renamed ? left : '_UNSET'}`;
}

/** The field of a value whose `tag`, or whose own key where that is not given, is none of `known`. */
function unrecognised(tag: string | undefined, known: readonly string[]): string {
    const [other, meta] = tag === undefined ? [' | str', ''] : ['', `, "tag": ${quoted(tag)}`];
    const values = known.map((value) => quoted(value)).join(', ');
    const field = `_dataclasses.field(metadata={"known": [${values}]${meta}})`;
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
