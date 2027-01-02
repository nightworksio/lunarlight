// A search of things held in order, by halves.

/** How many of the places from 0 to `length` `before` holds of, it holding of each up to one and none after. */
export function search(length: number, before: (place: number) => boolean): number {
    let [low, high] = [0, length];
    while (low < high) {
        const middle = Math.floor((low + high) / 2);
        if (before(middle)) {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    return low;
}
