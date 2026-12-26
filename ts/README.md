# viewwire

The library ViewWire apps are written with, in TypeScript: widgets,
layout, and views. The smallest app:

```ts
import { type App, Label, type View, serveOnStdin } from "viewwire";

class Hello implements App<never> {
  update(): void {}

  view(): View<never> {
    return new Label("Hello");
  }
}

await serveOnStdin(new Hello());
```

[The SDK: writing an app](../docs/sdk.md) is the guide, and the
[widget reference](../docs/widget-reference.md) has every widget.
`viewwire/testing` is `Bench`, which tests an app on the display's real
scene. `scripts/check.sh` runs every check, with Bun at the version
that WireOS's `tools.lock` names; `test/docs.test.ts` fails if a
document shows code that is not an example in `test/docs`.
