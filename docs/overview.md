# ViewWire documentation

## Main documents

- [Design philosophy](philosophy.md): what ViewWire is for, its
  principles, and the terms used everywhere else
- [Widgets, layers, and the scene graph](scene-graph.md): how a UI is
  built, drawn, and pressed, from widgets down to draw commands
- [The SDK: writing an app](sdk.md): the guide to the TypeScript
  package apps are written with, from the smallest app to views,
  animation, custom widgets, layers, tests, and building; its examples
  are compiled
- [Widgets](widgets.md): the design of the widget tree, its layout, and
  its input; the three levels an app can be written at; and views, with
  which most apps describe their widgets for their state: the
  concepts and the reasons, with the code in the SDK document
- [Widget reference](widget-reference.md): each widget, from the most
  general to the most specialized, with its options, their defaults,
  and an example
- [Protocol](protocol.md), defined in
  [`proto/viewwire/v1/viewwire.proto`](../proto/viewwire/v1/viewwire.proto)
- [Design decisions](design-decisions.md), with their rationale, and
  [open questions](open-questions.md), not decided yet

## Where to start

Everyone: read the [design philosophy](philosophy.md), then
[how an app works](../README.md#how-an-app-works) in the README. Then
follow the path for what you are doing:

| You are | Read, in order |
|---|---|
| Writing an app | [The SDK](sdk.md), which is enough by itself. Then the [widget reference](widget-reference.md) for each widget's options, and [Widgets](widgets.md) when you need a widget's design. [The scene graph](scene-graph.md) only to work with layers directly. The protocol is not needed |
| Working on the display or the protocol | [The scene graph](scene-graph.md), then the [protocol](protocol.md), then the special topics below |
| Taking part in design decisions | The [design decisions](design-decisions.md), the [open questions](open-questions.md), and [improving the widgets](widget-roadmap.md) |

When something goes wrong, see [troubleshooting](troubleshooting.md):
WebGPU and HDR.

## Special topics

- [Offscreen subtrees and subtree effects](offscreen-subtrees.md), such as
  the glass lens on the launcher's icons
- [Direct manipulation](direct-manipulation.md): moving layers with the
  finger on the display, without a round trip
- [Improving the widgets](widget-roadmap.md): what current UI frameworks
  suggest for the widgets, and what to do next, in order
- [Security](security.md): what the display guarantees against a hostile
  app, and what is left to the app
- [Performance](performance.md): budgets, measurements, and what scenes
  with many layers cost
- [Robustness](robustness.md): how the display recovers when the GPU, the
  connection, or a download fails

## Elsewhere

- [WireOS's documentation](https://github.com/wireos-dev/wireos/blob/main/docs/overview.md):
  the system that runs apps, each in a process of its own, with a
  launcher; its security; and how to run the demo, also over HTTPS
- [WireOS's design decisions](https://github.com/wireos-dev/wireos/blob/main/docs/design-decisions.md):
  among them the language that widgets and apps are written in, and the
  sandbox an app is started in. For both, WireOS's documents are the
  ones to follow
- [Changelog](../CHANGELOG.md)
- [TODO](../TODO.md): planned work, by section and priority
- The README in other languages, which may lag behind the English one:
  [繁體中文](translations/zh-TW/README.md) and
  [简体中文](translations/zh-CN/README.md)
