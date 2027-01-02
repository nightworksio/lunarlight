// A path template is read as the Rust crate `lunarlight-http` reads one, held to its own vectors.
import { expect, test } from 'vitest';

import { partOf } from '../../tools/files.ts';
import { HTTP_PARTS } from '../../tools/parts.ts';
import { failures, fields, text } from '../../tools/vectors.ts';
import { Matching, TemplateError } from '../src/index.ts';
import { segments } from '../src/template.ts';

test('a template is checked as every vector of http’s template/check/ says', async () => {
    const checks = partOf('http', HTTP_PARTS, 'cassette');
    expect(checks.length).toBeGreaterThan(25);
    const parameters = (input: Readonly<Record<string, unknown>>) => ({
        parameters: segments(text(fields(input, ['template'])['template'])).flatMap(
            ({ names }) => names,
        ),
    });
    expect(await failures(checks, parameters)).toEqual([]);
});

test('a template that is refused is refused by the rules, with the crate’s words', () => {
    const refused = (template: string) => {
        try {
            new Matching().path(template);
        } catch (error) {
            return error as TemplateError;
        }
        throw new Error(`${template} is read`);
    };
    const adjacent = refused('/notes/{a}{b}');
    expect(adjacent).toBeInstanceOf(TemplateError);
    expect([adjacent.name, adjacent.kind, adjacent.message]).toEqual([
        'TemplateError',
        'adjacent',
        'two parameters are parted by text',
    ]);
    for (const [template, kind, message] of [
        [`/${'a'.repeat(2048)}`, 'too_long', 'the path template is longer than is read'],
        ['notes', 'relative', 'a path template starts with `/`'],
        [
            '/a b',
            'character',
            'a path template holds, outside its parameters, only what a path segment holds as it is: no whitespace, `?`, `#`, `%`, backslash or control character',
        ],
        ['//a', 'empty_segment', 'a path template holds no empty segment but the last'],
        ['/a/..', 'dot_segment', 'a path template holds no `.` or `..` segment'],
        ['/a/.', 'dot_segment', 'a path template holds no `.` or `..` segment'],
        ['/{a', 'unclosed', 'a parameter is not closed with `}`'],
        ['/{a}{b', 'adjacent', 'two parameters are parted by text'],
        ['/a}', 'unopened', 'a `}` closes no parameter'],
        ['/{a{b}}', 'nested', 'parameters do not nest'],
        [
            '/{1a}',
            'name',
            'a parameter is named by an ASCII letter or `_`, then ASCII letters, digits and `_`',
        ],
        ['/{a}-{a}', 'repeated', 'a parameter is named once'],
        ['/{a}/{a}', 'repeated', 'a parameter is named once'],
        // Each segment is read in turn, so what is wrong first is told.
        ['/{a}/{a}/..', 'repeated', 'a parameter is named once'],
        [
            '/{+a}/{b}',
            'rest',
            'a parameter that takes the rest of a path is the whole last segment',
        ],
        ['/{a}/../{a}', 'dot_segment', 'a path template holds no `.` or `..` segment'],
    ] as const) {
        const error = refused(template);
        expect([error.kind, error.message], template).toEqual([kind, message]);
    }
    // The constructor reads the templates it is given as `path` does.
    expect(() => new Matching(['/{a}{b}'])).toThrow(TemplateError);
    expect(segments('/a/{x}-{y}.json/')).toEqual([
        { texts: ['a'], names: [], rest: false },
        { texts: ['', '-', '.json'], names: ['x', 'y'], rest: false },
        { texts: [''], names: [], rest: false },
    ]);
    expect(segments('/a/{+x}')).toEqual([
        { texts: ['a'], names: [], rest: false },
        { texts: ['', ''], names: ['x'], rest: true },
    ]);
});
