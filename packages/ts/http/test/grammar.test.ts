// Whether a text is a URI, an IRI, a reference to either or a URI Template, as the Rust crate tells
// each.
import { expect, test } from 'vitest';

import { isIri, isIriReference, isUri, isUriReference, isUriTemplate } from '../src/index.ts';

test('a URI needs a scheme and a reference does not', () => {
    expect(isUri('https://example.com/a?b#c')).toBe(true);
    expect(isUri('mailto:someone@example.com')).toBe(true);
    expect(isUri('/a') || isUri('//example.com') || isUri('') || isUri('a')).toBe(false);
    expect(isUriReference('/a') && isUriReference('') && isUriReference('a?b#c')).toBe(true);
    expect(isUriReference('a:b/c') && isUriReference('b/a:c')).toBe(true);
    expect(isUriReference('a b') || isUriReference('?a b') || isUriReference('#a b')).toBe(false);
});

test('a scheme is a letter and then letters, digits and three marks', () => {
    expect(isUri('a+b-c.d9:x')).toBe(true);
    expect(isUri('9a:x') || isUri('a_b:x')).toBe(false);
    // What is before the first `:` of a relative reference would be a scheme, so its first segment
    // holds none.
    expect(isUriReference(':a') || isUriReference('_a:b')).toBe(false);
    expect(isUriReference('./a:b') && isUriReference('/a:b')).toBe(true);
});

test('an authority is a user, a host and a port', () => {
    expect(isUri('http://u:p@example.com:80/a?b#c')).toBe(true);
    expect(isUri('http://u p@example.com/')).toBe(false);
    expect(isUri('http://exa mple.com/')).toBe(false);
    expect(isUri('http://example.com:8a/')).toBe(false);
    expect(isUri('http://example.com:/')).toBe(true);
    expect(isUri('http://[::1]/') && isUri('http://[::1]:8080/')).toBe(true);
    expect(isUri('http://[::1/') || isUri('http://[::1]x/')).toBe(false);
    expect(isUri('http://[1.2.3.4]/') || isUri('http://[::1]:8a/')).toBe(false);
    expect(isUri('http://[v1.a:b]/') && isUri('http://[VF.x]/')).toBe(true);
    expect(isUri('http://[v.a]/') || isUri('http://[vg.a]/')).toBe(false);
    expect(isUri('http://[v1.]/') || isUri('http://[v1]/') || isUri('http://[v1.a b]/')).toBe(
        false,
    );
});

test('a part takes its own characters and an escape of two hexadecimal digits', () => {
    expect(isUri('http://example.com/a%20b?c=d&e#f/g?h')).toBe(true);
    expect(isUri('http://ex%41/')).toBe(true);
    expect(isUri('http://ex%4/') || isUri('http://ex%g1/') || isUri('http://example.com/a%2')).toBe(
        false,
    );
    expect(isUri('http://example.com/a#b#c') || isUri('http://example.com/a?b c')).toBe(false);
    expect(isUri('http://example.com/a\u00e9')).toBe(false);
});

test('an IRI takes every script, and its query the private use areas', () => {
    expect(isIri('https://\u00e9xample.com/\u00e9t\u00e9?\u00e9#\u00e9')).toBe(true);
    expect(isIri('http://example.com/\u{e1000}\ufdf0\uf900\u00a0\ud7ff\ufdcf\uffef')).toBe(true);
    expect(isIri('http://example.com/\u{10000}\u{efffd}')).toBe(true);
    expect(isIri('/\u00e9t\u00e9')).toBe(false);
    expect(isIriReference('/\u00e9t\u00e9') && isIriReference('\u00e2')).toBe(true);
    expect(isIriReference('\u00e9 t')).toBe(false);
    for (const outside of [
        '\u0080',
        '\u009f',
        '\ue000',
        '\ufdd0',
        '\ufff0',
        '\u{1fffe}',
        '\u{e0000}',
        '\u{f0000}',
        '\u{100000}',
    ]) {
        expect(isIri(`http://example.com/${outside}`)).toBe(false);
    }
    expect(isIri('http://example.com/?\ue000\uf8ff\u{f0000}\u{10fffd}')).toBe(true);
    expect(isIri('http://example.com/?\u{ffffe}')).toBe(false);
    expect(isIri('http://example.com/#\ue000')).toBe(false);
    expect(isUri('http://example.com/?\ue000')).toBe(false);
});

test('a template is literals and expressions in braces', () => {
    for (const taken of [
        '',
        'https://example.com/{user}/repos{?page,per_page}',
        '{+path}{#frag}{.ext}{/seg*}{;p}{?q}{&r}{=s}{,t}{!u}{@v}{|w}',
        '{var:1}{var:9999}{a.b}{a_b%20}',
        'a{+b}c{d:3}{e*}{f.g}',
        '\ue000{a}\u00e9%41',
    ]) {
        expect(isUriTemplate(taken)).toBe(true);
    }
    for (const refused of [
        '{user',
        '}',
        'a}',
        'a b',
        '{}',
        '{*}',
        '{a,}',
        '{a.}',
        '{a..b}',
        '{a:0}',
        '{a:10000}',
        '{a:}',
        '{a:1x}',
        '{a:1:2}',
        '{a b}',
        '{a-b}',
        '%2',
        '\u0080',
        '<',
    ]) {
        expect(isUriTemplate(refused)).toBe(false);
    }
});
