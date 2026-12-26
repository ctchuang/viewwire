// A counter, an example of docs/sdk.md: an app's state, its messages, its
// `update`, and its `view`. docs.test.ts checks that the document shows
// it as it is here.

// #region counter
import {
  type App,
  Button,
  type ButtonStyle,
  Column,
  Label,
  Stack,
  type View,
  element,
  hex,
  unreachable,
} from "viewwire";

/** What the counter's buttons send. */
export type Msg =
  | { readonly kind: "add"; readonly amount: number }
  | { readonly kind: "reset" };

const BUTTON: ButtonStyle = {
  background: hex(0x2f6fed),
  pressedBackground: hex(0x1f4fb5),
  text: hex(0xffffff),
};

export class Counter implements App<Msg> {
  private count = 0;

  update(message: Msg): void {
    switch (message.kind) {
      case "add":
        this.count += message.amount;
        break;
      case "reset":
        this.count = 0;
        break;
      default:
        unreachable(message);
    }
  }

  view(): View<Msg> {
    const column: View<Msg> = element(new Column({ gap: 8 }), {
      children: [
        new Label(String(this.count), { color: hex(0xffffff) }),
        new Button("+1", BUTTON, { onTap: { kind: "add", amount: 1 } }),
        new Button("+10", BUTTON, { onTap: { kind: "add", amount: 10 } }),
        this.count > 0 &&
          new Button("Reset", BUTTON, { onTap: { kind: "reset" } }),
      ],
    });
    // The root widget fills the viewport: a stack centers the column.
    return element(new Stack(), {
      style: { backgroundColor: hex(0x0e1116) },
      children: column,
    });
  }
}
// #endregion
