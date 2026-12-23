# Troubleshooting

## Which renderer is drawing

The web viewer renders with WebGPU when it can, and with WebGL 2 otherwise
(see [design decision 4](design-decisions.md)). The debug overlay in the
bottom right corner of the page shows which one draws. When it is WebGL 2,
the overlay also shows why WebGPU is not used, on a line that starts with
`Not WebGPU:`. The browser console logs the same reason.

To force one renderer, add `renderer=webgpu` or `renderer=webgl` to the
page's query string, for example `http://localhost:8080/?renderer=webgl`.

## "Not WebGPU: insecure context"

Browsers offer WebGPU only to
[secure contexts](https://developer.mozilla.org/docs/Web/Security/Secure_Contexts):
pages served over HTTPS, and pages on `localhost`. The demo server serves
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
- **Serve the page over HTTPS**, behind a reverse proxy, as the next
  section describes. This is the way for a server that others connect to.

## Serving the demo over HTTPS

The demo server speaks plain HTTP and WebSocket. To serve it on the
internet, put a reverse proxy in front of it that terminates TLS. The
proxy listens on ports 80 and 443 and forwards everything, the WebSocket
at `/ws` included, to the demo server on a local port. Nothing in ViewWire
changes: on a page served over HTTPS, the web viewer connects with `wss:`
to the same host, and downloads images from it.

This also gives the page a secure context, so it gets WebGPU (see the
previous section), and it means the demo server needs no privileged port.

With [Caddy](https://caddyserver.com/), which obtains and renews the
certificate from Let's Encrypt by itself, on Debian or Ubuntu:

1. Point a DNS name, such as `demo.example.com`, at the server, and allow
   TCP ports 80 and 443 through its firewall. Port 80 is needed for the
   certificate authority's challenge and to redirect to HTTPS.
2. Install Caddy: `sudo apt install caddy`. It runs as a systemd service.
3. Replace `/etc/caddy/Caddyfile` with:

   ```
   demo.example.com {
       encode zstd gzip {
           # Caddy's default types, plus WebAssembly.
           match {
               header Content-Type text/*
               header Content-Type application/javascript*
               header Content-Type application/json*
               header Content-Type application/xml*
               header Content-Type image/svg+xml*
               header Content-Type application/wasm*
           }
       }
       reverse_proxy 127.0.0.1:8080
   }
   ```

   `encode` compresses responses, which makes the viewer's download
   about a quarter of its size. Caddy compresses only text by default,
   and not WebAssembly, the largest file, hence the list of types.
   `reverse_proxy` passes the `Host` header on unchanged, which the demo
   server needs: it refuses a WebSocket whose page's origin is not the
   host it was sent to.

4. Run the demo server on that local port only, so that it is reachable
   through the proxy alone:

   ```sh
   cargo run -p viewwire-demo-server -- --listen 127.0.0.1:8080
   ```

5. Reload Caddy: `sudo systemctl reload caddy`. Its log
   (`journalctl -u caddy`) says `certificate obtained successfully` once
   the certificate is in place, and `https://demo.example.com/` then
   opens the launcher.

Domains under some top-level domains, such as `.dev` and `.app`, are on
the browsers' HSTS preload list: browsers open them only over HTTPS, so
`http://` addresses do not work in a browser even before the certificate
is obtained.

Without a proxy, the demo server can listen on port 80 itself, but only as
root or with the capability to bind privileged ports, which on Linux is
granted with `sudo setcap cap_net_bind_service=+ep <binary>` and lost
whenever the binary is rebuilt.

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
- **An HDR display, as the browser reports it** (`the display is not HDR`).
  The viewer asks with the CSS media query `(dynamic-range: high)`. On
  macOS, a built-in Liquid Retina XDR display, or an external HDR display
  with HDR turned on, qualifies. On Windows, turn on **Use HDR** in the
  display settings.
- **Extended tone mapping in the browser** (`the browser has no extended
  tone mapping`). Chromium-based browsers have it; other browsers may not
  yet.

The viewer checks when the page loads: after moving the window to another
display, or turning HDR on or off, reload the page.
