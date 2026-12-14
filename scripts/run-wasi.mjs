// Cargo target runner for wasm32-wasip1 tests. No host paths are preopened.
import { readFile } from "node:fs/promises";
import { WASI } from "node:wasi";

const [binary, ...args] = process.argv.slice(2);
const wasi = new WASI({ version: "preview1", args: [binary, ...args] });
const { instance } = await WebAssembly.instantiate(
  await readFile(binary),
  wasi.getImportObject(),
);
process.exitCode = wasi.start(instance);
