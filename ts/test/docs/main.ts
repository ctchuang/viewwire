// The main module of the counter, an example of docs/sdk.md. docs.test.ts
// checks that the document shows it as it is here.

// #region main
import { serveOnStdin } from "viewwire";
import { Counter } from "./counter.ts";

try {
  await serveOnStdin(new Counter());
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exit(1);
}
// #endregion
