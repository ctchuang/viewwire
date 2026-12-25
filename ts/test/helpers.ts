// What the tests of the layer level share.

import { create, toBinary } from "@bufbuild/protobuf";
import {
  AppToDisplaySchema,
  type Operation,
  type Transaction,
} from "../gen/viewwire/v1/viewwire_pb.js";
import type { SceneProxy } from "../src/scene-proxy.ts";
import type { Display } from "./display.ts";

/** A transaction as the message that carries it to the display. */
export function encode(transaction: Transaction): Uint8Array {
  const body = { case: "transaction" as const, value: transaction };
  return toBinary(AppToDisplaySchema, create(AppToDisplaySchema, { body }));
}

/** Applies the pending changes to the display's scene, which validates
 * them exactly as a real display would, and throws if it rejects them. */
export function apply(ui: SceneProxy, display: Display, now = 0): void {
  const transaction = ui.takeTransaction();
  if (transaction) {
    display.apply(encode(transaction), now);
  }
}

/** The pending changes, which there must be. */
export function taken(ui: SceneProxy): Transaction {
  const transaction = ui.takeTransaction();
  if (!transaction) {
    throw new Error("no transaction");
  }
  return transaction;
}

/** The last operation of a transaction. */
export function last(transaction: Transaction): Operation["kind"] {
  const operation = transaction.operations.at(-1);
  if (!operation) {
    throw new Error("an empty transaction");
  }
  return operation.kind;
}
