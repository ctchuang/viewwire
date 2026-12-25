# ViewWire Design Philosophy

ViewWire is a remote UI framework. The application runs in one place, the
pixels are produced in another, and what travels between them is a description
of the UI rather than a picture of it.

This document records the principles behind the design. It is the reference
for judging whether a proposed feature or change belongs in ViewWire.

## Terms

These names are used throughout the documents and the code. In short,
the app runs on a server, and the display runs on the user's device, as a
browser does:

| Term | Meaning | Not called |
|---|---|---|
| **app** | The headless process that runs the application logic and builds the scene graph | backend, server |
| **display** | The generic program on the user's device that draws the layers and forwards input, such as the web display or a native display for macOS | viewer, client, thin client, frontend |
| **server** | A machine or a program that runs apps, such as the WireOS server; never the name of a role | |
| **scene graph** | The UI as a tree of layers, which the app builds and the display draws | |
| **connection**, **transport** | The channel between an app and a display | |
| **screen** | The hardware the display draws on; never called a display | display, monitor |
| **bundled app** | An app installed on the device together with a native display (principle 1) | local mode |

Server and client are avoided for the roles: in X11, a remote UI too,
the user's end was the server, the reverse of what the words mean on
the web. Display is X11's own word for that end
([design decision 22](design-decisions.md#22-the-program-on-the-users-device-is-called-the-display)).

Within the app side, an app that runs another app inside one of its layers
is that app's **host**.

## 1. The app lives in the cloud and is headless

A ViewWire app runs on a server, typically Linux, with no GUI environment: no
X11, no Wayland, no GPU, no window manager. The app links the ViewWire library,
builds a scene graph (i.e., a tree of layers) in memory, and serves it over
a network connection.

Consequences:

- The app side must never depend on a display server, a GPU, or a font
  rasterizer being present on the host.
- An app is an ordinary server process. It can be containerized, sandboxed,
  and deployed like any other service. WireOS starts every app in a
  sandbox
  ([WireOS: processes and sandboxes](https://github.com/wireos-dev/wireos/blob/main/docs/multiprocess-sandbox.md#the-sandbox)).
- An app is stateful, not RESTful: it keeps a session with each connected
  display, holding that display's scene graph and app state for as long as
  the display stays connected, idle or not. Every open display costs the
  server memory and a connection, so capacity is planned per session, as
  for a game server, not per request.

### Bundled apps are the second way to deploy

Running the app in the cloud is the default and the main goal. An app can
also be bundled with a native display and run on the user's device, for apps
that must work offline or keep their data on the device.

A bundled app keeps the split: the app is still a headless process of its
own, separate from the display, and they speak the same protocol over a
local channel such as a Unix domain socket instead of the network. The
display stays generic, and the same app can run in the cloud without
changes.

What a bundled app gives up is the security of placement (principle 6):
its code and data are on the device.

## 2. The device is only a display

The display runs on the user's device: a web browser, a Mac, a mobile OS. It has exactly two jobs:

1. Render the scene graph it receives.
2. Forward user input back to the app.

The display holds no application logic and no application data beyond what is
needed to draw the current UI. One display can show any ViewWire app.

The web display comes first. It renders with WebGPU, or WebGL where WebGPU
is not available, and is the reference implementation. Native displays for other platforms follow later.

## 3. Send layers, not pixels

This is the difference between ViewWire and VNC or RDP. Those protocols
capture a framebuffer on the server and ship it as compressed video or image
tiles. ViewWire transmits a retained scene graph and lets the display
composite it locally on its own GPU.

What this buys:

- **No compression artifacts.** There is no video codec in the path, so text
  and edges are never blurred or ringed. Output is rendered at the device's
  native resolution and pixel density.
- **Low bandwidth for typical UI.** A property change is a few bytes, not a
  repainted region.
- **Smoothness independent of the network.** See principle 5.

The protocol is designed to carry a large number of layers. Layer count is a
first-class scaling dimension, not an edge case.

## 4. A retained scene graph with declarative animation

The app describes the UI as a retained scene graph, and a compositor on the
display draws it.

- A **layer** is a node in a tree with geometry (bounds, position, anchor
  point, transform), content, and **style** (background, border, corner
  radius, shadow, masking).
- Layers have **animatable properties** such as opacity, position, and
  transform.
- Changes are grouped into **transactions** and applied atomically, so the
  display never shows a half-updated tree.
- **Animations** are declarative: a property, a from/to or keyframe set, a
  duration, an **easing** function, and a place on a **timeline** (begin time,
  delay, repeat, speed).

## 5. Animations run on the display

The app declares an animation once. The display evaluates it every frame
against its own clock and screen refresh rate.

The app does not send per-frame updates, and animation smoothness does not
depend on network latency or jitter. A 300 ms fade costs one message whether
the link is fast or slow.

This is why easing and timelines are part of the wire protocol rather than an
app-side convenience.

## 6. Security through placement

ViewWire exists so that the application can live in a secure, locked-down
environment, while the device, whose security is much harder to guarantee, is
reduced to a screen and input terminal.

- Application code, business logic, credentials, and data stay on the server.
  Only what is visible on screen reaches the device.
- A compromised device exposes what that user could already see and do through
  the UI, not the application or its data store.
- The display is small, generic, and contains nothing app-specific, which keeps
  it auditable.
- The model pairs well with hardened devices such as Chrome OS with secure
  boot, where the web display runs inside an already verified software stack.

The trust boundary is the wire. The app must treat everything arriving from a
display as untrusted input, and the display must treat the layer stream as data
to draw, never as code to execute.

These benefits need the app to run on a server. A bundled app (principle 1)
keeps the trust boundary between the two processes, but not the protection
of the app's code and data.

## 7. The transport is replaceable

The first transport between app and display is WebSocket, because it works
everywhere a browser does.

The protocol must not depend on WebSocket specifics. It assumes only a
bidirectional message channel, so that other transports, for example WebRTC
data channels, can be substituted later without changing the layer model or
the message format.

## 8. Rust first, portable by design

ViewWire is implemented in Rust. The same language covers the app library
and, compiled to WebAssembly, the web display, so the protocol
definition and layer model are shared code rather than two implementations
kept in sync by hand.

This holds up to the scene graph. The widgets and the apps above it are
to be written in TypeScript, with the protocol as the boundary between
the two languages; the decision and its reasons are in
[WireOS's design decision 11](https://github.com/wireos-dev/wireos/blob/main/docs/design-decisions.md#11-widgets-and-everything-above-them-are-written-in-typescript).

A rewrite in Rattle is a long-term goal. Rattle currently targets only x86,
which rules it out for a display that must run in the browser and on mobile
devices. To keep that door open:

- Keep the core small and its dependencies few.
- Specify the wire protocol independently of any implementation language.
- Avoid designs that lean on Rust-specific machinery where a plain one works.

## Non-goals

- **Remoting existing desktop applications.** ViewWire is a framework that
  apps are written against, not a screen-scraping protocol for unmodified
  software.
- **Video or framebuffer streaming.** There is no fallback mode that sends
  encoded frames.
- **Running application logic in the display.** The display does not execute
  app-supplied code. A bundled app runs on the device, but as its own
  process beside the display.
