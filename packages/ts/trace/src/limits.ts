// How much is kept of what a service says of its work.

import { counted } from '@nightworksio/lunarlight-shared';

/**
 * How much a tracer, a logger or a meter keeps, and how often what it keeps is due to be sent.
 *
 * Memory is bounded: a span or a log record that ends while the queue is full is dropped and
 * counted, rather than held or waited for, as a request is never slowed for its trace; the queue is
 * full at so many records or so many bytes, whichever comes first; a record keeps so many attributes
 * and no more; a text is kept to so many bytes; and a metric keeps so many sets of attributes, past
 * which a point is counted under the one set OpenTelemetry names for what overflowed.
 *
 * Each method that changes a limit gives a limits of its own, and leaves this one as it is.
 */
export class Limits {
    // The limits a tracer has unless it is given its own, those an OTLP batch exporter has by
    // default: 2048 records held, 512 of them sent at once, 128 attributes to a record, and what was
    // held sent once it has waited five seconds; a text of at most 4 KiB; and 2000 sets of
    // attributes to a metric, the most an OpenTelemetry SDK keeps by default. The records held take
    // 8 MiB at most, which an exporter has no limit of: 4 KiB for each of 2048, where the texts of
    // one may take half a megabyte.
    #records = 2048;
    #batch = 512;
    #attributes = 128;
    #value = 4096;
    #wait = 5000;
    #series = 2000;
    #bytes = 8 * 1024 * 1024;

    /**
     * The same, holding at most `records` spans or log records that have ended and are not sent
     * yet.
     *
     * @throws RangeError where it is no count
     */
    records(records: number): Limits {
        return this.#with({ records: counted(records, 'the most records held') });
    }

    /**
     * The same, sending at most `batch` records in one request, and at least one.
     *
     * @throws RangeError where it is no count
     */
    batch(batch: number): Limits {
        return this.#with({ batch: Math.max(1, counted(batch, 'the most records sent at once')) });
    }

    /**
     * The same, keeping at most `attributes` attributes of a record.
     *
     * @throws RangeError where it is no count
     */
    attributes(attributes: number): Limits {
        return this.#with({ attributes: counted(attributes, 'the most attributes kept') });
    }

    /**
     * The same, keeping at most `value` bytes of a text: an attribute's, a span's name and the words
     * of its status, and a log record's body.
     *
     * @throws RangeError where it is no count
     */
    value(value: number): Limits {
        return this.#with({ value: counted(value, 'the most bytes of a text kept') });
    }

    /**
     * The same, holding a record that has ended at most `milliseconds` before it is due to be sent.
     *
     * @throws RangeError where it is no count
     */
    wait(milliseconds: number): Limits {
        return this.#with({ wait: counted(milliseconds, 'the longest wait') });
    }

    /**
     * The same, keeping at most `series` sets of attributes of a metric, and at least one: a point
     * of a set past them is counted under the set that says it overflowed.
     *
     * @throws RangeError where it is no count
     */
    series(series: number): Limits {
        return this.#with({ series: Math.max(1, counted(series, 'the most sets of attributes')) });
    }

    /**
     * The same, holding records that have ended and are not sent yet of at most `bytes` bytes
     * together. A record counts for the texts it holds and a fixed number of bytes for itself, each
     * attribute and each value of a list.
     *
     * @throws RangeError where it is no count
     */
    bytes(bytes: number): Limits {
        return this.#with({ bytes: counted(bytes, 'the most bytes held') });
    }

    /** The most records held. */
    mostRecords(): number {
        return this.#records;
    }

    /** The most records sent in one request. */
    mostBatch(): number {
        return this.#batch;
    }

    /** The most attributes a record keeps. */
    mostAttributes(): number {
        return this.#attributes;
    }

    /** The most bytes of a text kept. */
    mostValue(): number {
        return this.#value;
    }

    /** The longest a record that has ended is held before it is due, in milliseconds. */
    mostWait(): number {
        return this.#wait;
    }

    /** The most sets of attributes a metric keeps. */
    mostSeries(): number {
        return this.#series;
    }

    /** The most bytes the records held take together. */
    mostBytes(): number {
        return this.#bytes;
    }

    /** Every limit. */
    toJSON(): object {
        return {
            records: this.#records,
            batch: this.#batch,
            attributes: this.#attributes,
            value: this.#value,
            wait_ms: this.#wait,
            series: this.#series,
            bytes: this.#bytes,
        };
    }

    /** These limits, with those `changed` names in place of their own. */
    #with(changed: {
        readonly records?: number;
        readonly batch?: number;
        readonly attributes?: number;
        readonly value?: number;
        readonly wait?: number;
        readonly series?: number;
        readonly bytes?: number;
    }): Limits {
        const made = new Limits();
        made.#records = changed.records ?? this.#records;
        made.#batch = changed.batch ?? this.#batch;
        made.#attributes = changed.attributes ?? this.#attributes;
        made.#value = changed.value ?? this.#value;
        made.#wait = changed.wait ?? this.#wait;
        made.#series = changed.series ?? this.#series;
        made.#bytes = changed.bytes ?? this.#bytes;
        return made;
    }
}
