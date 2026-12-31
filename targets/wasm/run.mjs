import { readFile } from "node:fs/promises";
import { writeSync } from "node:fs";
import { instantiateTern } from "./tern-host.mjs";

try {
  if (!process.argv[2]) throw new Error("Usage: node run.mjs app.wasm");
  const wasm = await readFile(process.argv[2]);
  const app = await instantiateTern(wasm, part => process.stdout.write(part));
  process.exitCode = app.run();
} catch (error) {
  // Explicitly report the trap and let Node shut down naturally. The
  // uncaught-exception path can stall after emitting a correct Wasm trap.
  // Do not force process.exit(), which can discard buffered stdout.
  process.exitCode = 1;
  const detail = error instanceof Error ? (error.stack || error.message) : String(error);
  try { writeSync(2, detail + "\n"); }
  catch { /* stderr is unavailable; retain nonzero exit status. */ }
}
