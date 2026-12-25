# Troubleshooting

## Which renderer is drawing

The web display renders with WebGPU when it can, and with WebGL 2 otherwise
(see [design decision 4](design-decisions.md)). The debug overlay in the
bottom right corner of the page shows which one draws. When it is WebGL 2,
the overlay also shows why WebGPU is not used, on a line that starts with
`Not WebGPU:`. The browser console logs the same reason.

To force one renderer, add `renderer=webgpu` or `renderer=webgl` to the
page's query string, for example `http://localhost:8080/?renderer=webgl`.

## "Not WebGPU: insecure context"

Browsers offer WebGPU only to
[secure contexts](https://developer.mozilla.org/docs/Web/Security/Secure_Contexts):
pages served over HTTPS, and pages on `localhost`. The WireOS server serves
plain HTTP, so a page opened at `http://localhost:8080/` gets WebGPU, but
the same page opened from another machine, at an address such as
`http://203.0.113.7:8080/`, does not, and falls back to WebGL 2.

Ways to get WebGPU:

- **Mark the address as secure in Chrome**, for testing on your own
  machine:
  1. Open `chrome://flags/#unsafely-treat-insecure-origin-as-secure`.
  2. Enter the page's origin, such as `http://203.0.113.7:8080` (scheme,
     host, and port, without a path). Separate several origins with
     commas.
  3. Set the flag to **Enabled** and click **Relaunch**.

  This affects only that browser, and only for the origins you entered. It
  makes Chrome treat a connection that is not encrypted as secure, so use
  it only for development.
- **Forward a local port over SSH**, so that the page is on `localhost`:

  ```sh
  ssh -L 8080:localhost:8080 <server>
  ```

  Then open `http://localhost:8080/`.
- **Serve the page over HTTPS**, behind a reverse proxy, as
  [Building and running WireOS](https://github.com/wireos-dev/wireos/blob/main/docs/building-and-running.md#serving-it-over-https)
  describes. This is the way for a server that others connect to.

## "Not WebGPU: this browser does not offer WebGPU"

The browser has no WebGPU, or has it turned off. Use a browser version that
ships it, or keep using WebGL 2, which draws the same pixels.

## "Not WebGPU" with another message

WebGPU is present but could not be set up, for example because the browser
found no suitable GPU adapter or blocks the GPU. The message is the
browser's. In Chrome, `chrome://gpu` shows whether WebGPU is enabled and
why not.

## "HDR: off"

The debug overlay's `HDR:` line says whether colors brighter than SDR white
are shown. They need all of:

- **The WebGPU renderer.** WebGL cannot show HDR (`WebGL cannot show HDR`).
  See the sections above for why WebGPU may not be used.
- **An HDR screen, as the browser reports it** (`the screen is not HDR`).
  The display asks with the CSS media query `(dynamic-range: high)`. On
  macOS, a built-in Liquid Retina XDR screen, or an external HDR screen
  with HDR turned on, qualifies. On Windows, turn on **Use HDR** in the
  display settings.
- **Extended tone mapping in the browser** (`the browser has no extended
  tone mapping`). Chromium-based browsers have it; other browsers may not
  yet.

The display checks when the page loads: after moving the window to another
screen, or turning HDR on or off, reload the page.
