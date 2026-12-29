// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
// The part of stationowl that is WebAssembly, in a worker, so that a very large plant does not
// stop the page. It takes [number, name, argument] and answers [number, what came out].

interface Exports {
  memory: WebAssembly.Memory;
  bench_input(length: number): number;
  bench_output(): number;
  bench_read(): number;
  bench_step(seconds: number): number;
  bench_draw(): number;
  bench_act(): number;
  bench_restart(): void;
  bench_style(): number;
}

export type Work = "read" | "step" | "draw" | "act" | "restart" | "style";

const ready = WebAssembly.instantiateStreaming(fetch(new URL("../../stationowl.wasm", import.meta.url)), {}).then(
  (made) => made.instance.exports as unknown as Exports,
);

function work(bench: Exports, name: Work, argument: string | number): string {
  if (name === "restart") {
    bench.bench_restart();
    return "";
  }
  if (typeof argument === "string") {
    const bytes = new TextEncoder().encode(argument);
    // the memory may have moved, so it is looked up after the call
    const place = bench.bench_input(bytes.length);
    new Uint8Array(bench.memory.buffer, place, bytes.length).set(bytes);
  }
  const length = name === "step" ? bench.bench_step(Number(argument)) : bench[`bench_${name}`]();
  return new TextDecoder().decode(new Uint8Array(bench.memory.buffer, bench.bench_output(), length));
}

addEventListener("message", async (event: MessageEvent<[number, Work, string | number]>) => {
  const [number, name, argument] = event.data;
  try {
    postMessage([number, work(await ready, name, argument)]);
  } catch (error) {
    postMessage([number, undefined, String(error)]);
  }
});
