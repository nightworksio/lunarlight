// The timers a Worker sets, counted, for a test that holds an adapter to leaving none behind. A
// Worker's main module imports it before anything sets a timer, and from then on it stands in
// front of setTimeout and clearTimeout. `timers` writes the count as
// `lunarlight_testkit::hosted::Timers` reads it: how many were set, and how many of those wait,
// neither cleared nor gone off.
let set = 0;
const waiting = new Set();
const setTimer = globalThis.setTimeout;
const clearTimer = globalThis.clearTimeout;
globalThis.setTimeout = (handler, milliseconds, ...given) => {
  set += 1;
  const timer = setTimer(() => {
    waiting.delete(timer);
    handler(...given);
  }, milliseconds);
  waiting.add(timer);
  return timer;
};
globalThis.clearTimeout = (timer) => {
  waiting.delete(timer);
  clearTimer(timer);
};

/** The count, `<set> <waiting>`. */
export const timers = () => `${set} ${waiting.size}`;
