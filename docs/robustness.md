# Robustness

What the web display does when something it depends on fails: the GPU, the
connection to the app, a picture's download, or the app itself. The aim is
that the display recovers by itself whenever it can, without the user
reloading the page, and that it reports the error while it cannot.

## Losing the GPU

### What happens

The browser can take the GPU away from a page at any time: when the GPU
driver restarts or is updated, when the GPU process crashes, when the
system runs short of GPU memory, or when a laptop switches between GPUs.
The page then has:

- for WebGPU, a **lost device**: its `lost` promise resolves, and every
  call on it is a no-op;
- for WebGL 2, a **lost context**: the canvas fires `webglcontextlost`,
  and every call on it is a no-op;
- for 2D canvases, which the display draws text in, a **lost context** as
  well, which draws nothing, and which Chrome may take long to restore.

All GPU resources are lost: buffers, textures, pipelines, the uploaded
text and pictures, and the offscreen images. State held outside the GPU
survives: the scene graph, its animations, the
connection to the app, and the pictures as downloaded.

### What the display does

1. **It detects the loss.** WebGPU's `lost` promise, `isContextLost()` on
   the WebGL and 2D contexts, and the `webglcontextlost` event mark the
   renderer as lost. The display then skips drawing, and keeps the scene
   dirty, so that it draws as soon as it can again. It logs a warning to the
   console, and says in its status line that it is setting the renderer up
   again.
2. **It sets up a new renderer**, of the same API, on the same canvas:
   - a WebGPU device can be requested again at once, from a new adapter;
   - a WebGL context is restored only for a page that requested it, by
     cancelling the `webglcontextlost` event, and only when the browser
     fires `webglcontextrestored`, so the display waits for that;
   - a lost 2D canvas for text is not waited for but replaced by a new
     one, since text drawn while it is lost would be blank, and would stay
     blank in the text cache.

   The new renderer starts with empty caches: text is rasterized again, and
   pictures uploaded again, as frames use them.
3. **It retries.** If setting up fails, for example while the GPU process
   is still restarting, it retries after 250 ms, with exponential
   backoff: twice as long after each further failure, up to 8 s.
4. **It draws again**, the scene as it is at that moment, with animations
   at the point they have reached, and clears its status line.

It stays with the same API: a canvas that had a WebGPU context cannot get a
WebGL one, so a display that cannot get a WebGPU device again keeps trying
rather than falling back to WebGL. The app is not notified: to the app, the
display only dropped some frames.

The code is in `crates/viewwire-web/src/renderer/mod.rs`
(`Renderer::start_recovery` and `Renderer::finish_recovery`) and
`renderer/recovery.rs`, which schedules the retries.

### How it is tested

`scripts/screenshots.py`, in the `wireos` repository, has a scene, `gpu-crash`, that crashes the
browser's GPU process through the DevTools Protocol
(`Browser.crashGpuProcess`), waits until the display has set its renderer
up again, without the page's time passing, and must then draw exactly the
pixels of the `home` scene, with both renderers. Other ways to lose the
GPU, used while developing it:

- `device.destroy()` on the WebGPU device, which can be reached by
  wrapping `GPUAdapter.prototype.requestDevice` in an init script;
- the `WEBGL_lose_context` extension's `loseContext()` and
  `restoreContext()` on the WebGL context.

`chrome://gpucrash` does nothing in headless Chrome.

## Losing the connection

When the WebSocket closes, the display says so in a message in the
middle of the screen, over the scene, which it dims, and
reconnects after 1 s, and again after each failure. Each connection is
a new session: the display starts from an empty scene graph, sends its
viewport first, and the app builds its scene from scratch. Until the
display is connected again, the old scene stays on screen, where nothing
responds; the message says why, and goes when the connection is back.

Not done yet: the app's state is lost with the session, since sessions
cannot be resumed; and reconnection has no backoff.

## Running an outdated display

A page left open while its server is updated reconnects to the new server
but keeps running the old display, which ignores operations it does not
know, such as those of a new feature, and so shows the app wrongly.
`scripts/build-web.sh` therefore gives each build of the web display an ID,
compiled into it and written next to it as `pkg/build-id`: its own release
and the commits since, or, when `VIEWWIRE_BUILD_ID` is set, what a system
that it is built into names as its version. On each connection, the display
fetches that file, bypassing any cache, and reloads the page if the server
offers another build. It reloads at most once for each build the server
names, so that a server or a cache that keeps serving the old display cannot
reload the page over and over; it logs a warning to the console instead. A
display built without an ID, such as by `cargo build` alone, never reloads.
See `crates/viewwire-web/src/build.rs`.

This covers the web display served by the same server as the app. A display
installed separately, such as a native one, will need capability negotiation
in the protocol (open question 5).

## Failing to download a picture

A picture that fails to download, or to decode, is drawn as nothing, and
retried when a frame uses it, with exponential backoff: a delay that
starts at 5 s and doubles with each failure, up to 5 minutes. See
`crates/viewwire-web/src/renderer/pictures.rs`.

## A faulty app

- **A transaction the display rejects**, for example one that refers to a
  layer that does not exist, is dropped whole, so the scene graph is never
  left half changed, and the display logs a warning to the console. In debug
  builds the app framework panics where an app sets such a value, naming it,
  rather than sending it.
- **A message that cannot be decoded** is dropped, with a warning.

## Open points

- Whether the display should notify the app that it lost the GPU, for
  example so that the app can lighten a heavy scene.
- Resuming a session after the connection is lost, so that the app keeps
  its state.
