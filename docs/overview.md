# ViewWire documentation

## Main documents

Read these in order to understand ViewWire:

- [Design philosophy](philosophy.md): what ViewWire is for, its
  principles, and the terms used everywhere else
- [Widgets, layers, and the scene graph](scene-graph.md): how a UI is
  built, drawn, and pressed, from widgets down to draw commands
- [Widgets](widgets.md): the design of the widget tree, its layout, and
  its input; the three levels an app can be written at; and views, with
  which most apps describe their widgets for their state
- [Protocol](protocol.md), defined in
  [`proto/viewwire/v1/viewwire.proto`](../proto/viewwire/v1/viewwire.proto)
- [Design decisions](design-decisions.md), with their rationale, and
  [open questions](open-questions.md), not decided yet
- [Troubleshooting](troubleshooting.md): running the demo, HTTPS, WebGPU,
  and HDR

## Special topics

- [Offscreen subtrees and subtree effects](offscreen-subtrees.md), such as
  the glass lens on the launcher's icons
- [Direct manipulation](direct-manipulation.md): moving layers with the
  finger on the viewer, without a round trip
- [Improving the widgets](widget-roadmap.md): what current UI frameworks
  suggest for the widgets, and what to do next, in order
- [Security](security.md): what the viewer guarantees against a hostile
  app, and what is left to the app
- [Performance](performance.md): budgets, measurements, and what scenes
  with many layers cost
- [Robustness](robustness.md): how the viewer recovers when the GPU, the
  connection, or a download fails

## Elsewhere

- [Changelog](../CHANGELOG.md)
- [TODO](../TODO.md): planned work, by section and priority
