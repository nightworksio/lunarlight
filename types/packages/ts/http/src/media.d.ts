/** The media type of a JSON body, asked for or answered. */
export declare const JSON_TYPE = "application/json";
/** The media type of a refusal written as a problem document (RFC 9457). */
export declare const PROBLEM_TYPE = "application/problem+json";
/** The media type of a form's fields, as a browser sends them. */
export declare const FORM_TYPE = "application/x-www-form-urlencoded";
/** The media type of bytes that say nothing of what they are. */
export declare const OCTET_STREAM_TYPE = "application/octet-stream";
/** The media type of an XML document that names no vendor. */
export declare const XML_TYPE = "application/xml";
/** The media type of plain text. */
export declare const TEXT_TYPE = "text/plain";
/** The media type of a web page. */
export declare const HTML_TYPE = "text/html";
/**
 * A media type, such as `application/vnd.api+json; charset=utf-8`: a type and a subtype, each a
 * token, and parameters, each a name and a token or a quoted string.
 *
 * What a caller asks of a media type is nearly always what it is beneath its parameters, and
 * whether it is JSON or XML whatever vendor's name it goes by: RFC 6839 names the `+json` and
 * `+xml` suffixes so that a reader can tell. The type, the subtype and a parameter's name carry no
 * case, so each is held in lower case; a parameter's value is kept as written.
 */
export declare class MediaType {
    #private;
    /** The most bytes of a media type that are read, its parameters among them. */
    static readonly MOST_BYTES = 1024;
    /** The most bytes of a type or a subtype (RFC 6838, section 4.2). */
    static readonly MOST_NAME_BYTES = 127;
    /** The most parameters read on one media type. */
    static readonly MOST_PARAMETERS = 16;
    private constructor();
    /**
     * `text` read as a media type, as a `Content-Type` writes one, with space around it read past;
     * nothing where it is not one: longer than {@link MediaType.MOST_BYTES}, a type or a subtype
     * longer than {@link MediaType.MOST_NAME_BYTES}, more than {@link MediaType.MOST_PARAMETERS}
     * parameters, or not wholly in the grammar. An empty parameter, as a `;` at the end writes one,
     * is read past.
     */
    static parse(text: string): MediaType | undefined;
    /**
     * `text` read as a media type as `reading` says, strictly as {@link MediaType.parse} reads it
     * or leniently, within the same bounds; nothing where it is not one.
     */
    static read(text: string, reading: MediaReading): MediaType | undefined;
    /** What the media type is beneath its parameters, its base value: type and subtype, in lower case. */
    essence(): string;
    /** The type, such as `application` or `text`. */
    type(): string;
    /** The subtype, such as `vnd.api+json`. */
    subtype(): string;
    /** What follows the subtype's last `+`, such as `json` or `xml`; nothing where nothing does. */
    suffix(): string | undefined;
    /** Whether the body is JSON: `application/json`, or any type with the `+json` suffix. */
    isJson(): boolean;
    /** Whether the body is XML: `application/xml` or `text/xml`, or any type with the `+xml` suffix. */
    isXml(): boolean;
    /** The value of the parameter `name`, whatever its case, as the first that names it writes it. */
    parameter(name: string): string | undefined;
    /**
     * Every parameter, in the order written, each name in lower case: a frozen copy, so that what a
     * caller does with it changes nothing the media type writes.
     */
    parameters(): readonly (readonly [string, string])[];
    /** The media type as a `Content-Type` writes it, each value quoted where it is no token. */
    written(): string;
}
/**
 * How a media type from elsewhere is read, as the Rust crate's `MediaReading` says it: `strict`, as
 * RFC 9110 writes one, or `lenient`, which also takes a parameter with no `=`, space around an `=`,
 * and an unquoted value that runs to the next `;` in printable ASCII but `"`, as some servers write
 * them. The type and the subtype are still tokens, a quoted string is still whole, and the bounds
 * are the same.
 */
export type MediaReading = 'strict' | 'lenient';
