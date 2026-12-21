// Runs a Rust test binary built for wasm32-wasip1 under Node's WASI, so a test can prove that
// what the native client computes, the web computes too.
//
// Usage: node native/native-tokens/tools/run-wasi.mjs TEST.wasm [libtest arguments]
import { readFile } from "node:fs/promises";
import { WASI } from "node:wasi";
import { argv, exit } from "node:process";

const [file, ...rest] = argv.slice(2);
const wasi = new WASI({ version: "preview1", args: [file, ...rest], env: {}, returnOnExit: true });
const module = await WebAssembly.compile(await readFile(file));
const instance = await WebAssembly.instantiate(module, wasi.getImportObject());
exit(wasi.start(instance));
