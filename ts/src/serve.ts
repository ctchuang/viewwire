// Running an app as a process of its own, for a host in another process.
//
// The host starts the app with one end of a connected pair of Unix domain
// sockets as its standard input. A socket carries bytes both ways, so the
// app reads and writes on that one descriptor, and its standard output
// and standard error stay free for logs. Messages are framed as stream.ts
// describes.

import { MAX_TIMER_MS } from "./interval.ts";
import type { IntoSceneGraphApp } from "./into.ts";
import { InputError, Session } from "./session.ts";
import { Frames, MAX_MESSAGE_LENGTH, frame } from "./stream.ts";
import { type Connect, type Stream, connectDescriptor } from "./transport.ts";

/** The limits of `serve`, which a test makes smaller. */
export interface ServeLimits {
  /** How long to wait for the host to report the viewport before building
   * the app's first UI anyway, in milliseconds. */
  readonly viewportTimeoutMs: number;
  /** How long the host may take nothing of a message that waits for it
   * before the app gives up, in milliseconds. */
  readonly sendTimeoutMs: number;
  /** How many bytes may wait for the host to take them before the app
   * gives up. */
  readonly maxQueued: number;
}

/** The limits of an app that is served to a real host. Two of the longest
 * messages may wait: nothing is ever queued while the host reads, and a
 * host that does not read must not make the app keep everything it would
 * have sent. */
export const SERVE_LIMITS: ServeLimits = {
  viewportTimeoutMs: 2000,
  sendTimeoutMs: 30_000,
  maxQueued: 2 * MAX_MESSAGE_LENGTH,
};

/**
 * Runs `app`, an `App` made of views or a `SceneGraphApp`, for the host
 * at the other end of standard input, until the host closes it. An app's
 * main module needs nothing else: `await serveOnStdin(new Counter())`.
 *
 * The promise is fulfilled when the host has closed the stream, and
 * rejected at once if standard input is not a socket, as when the program
 * is started from a shell, and later as `serve` says.
 */
export async function serveOnStdin(app: IntoSceneGraphApp): Promise<void> {
  await serve(await connectDescriptor(0), app);
}

/**
 * Runs `app` for the host at the other end of the stream that `connect`
 * opens, until the host closes it, which fulfills the promise.
 *
 * The promise is rejected, and the stream closed, if the stream fails, if
 * the host sends a message longer than a stream carries, if the app
 * throws or asks to be ticked at an interval that is not a finite number
 * of milliseconds, zero or more, or if the host stops reading: when it has taken nothing for
 * `sendTimeoutMs` of a message that waits for it, or when more than
 * `maxQueued` bytes wait. An app has nothing to do then but end, since
 * without its host it shows nothing.
 */
export function serve(
  connect: Connect,
  app: IntoSceneGraphApp,
  limits: ServeLimits = SERVE_LIMITS,
): Promise<void> {
  return new Promise((resolve, reject) => {
    const session = new Session(app);
    const frames = new Frames();
    let stream: Stream | undefined;
    let done = false;
    let started = false;
    let interval: number | undefined;
    let tickTimer: ReturnType<typeof setTimeout> | undefined;
    let sendTimer: ReturnType<typeof setTimeout> | undefined;
    let wakeTimer: ReturnType<typeof setTimeout> | undefined;
    /** The bytes given to the stream so far. */
    let written = 0;

    const finish = (error?: { reason: unknown }) => {
      if (done) {
        return;
      }
      done = true;
      clearTimeout(viewportTimer);
      clearTimeout(tickTimer);
      clearTimeout(sendTimer);
      clearTimeout(wakeTimer);
      stream?.close();
      if (error) {
        reject(error.reason);
      } else {
        resolve();
      }
    };
    /** Runs a step, and ends everything if it throws. */
    const guarded = (step: () => void) => {
      if (done) {
        return;
      }
      try {
        step();
      } catch (reason) {
        finish({ reason });
      }
    };

    /** How many bytes the host has taken so far. */
    const taken = () => written - (stream?.queued ?? 0);
    /** Gives up if the host takes nothing for a whole timeout. */
    const watchSending = () => {
      if (sendTimer !== undefined || !stream || stream.queued === 0) {
        return;
      }
      const before = taken();
      sendTimer = setTimeout(() => {
        sendTimer = undefined;
        if (stream && stream.queued > 0 && taken() === before) {
          const reason = new Error(
            `the host took nothing for ${limits.sendTimeoutMs} ms`,
          );
          finish({ reason });
        } else {
          watchSending();
        }
      }, limits.sendTimeoutMs);
    };

    /** Sends what the app changed, and follows its timer. */
    const settle = () => {
      // The interval can change, for example when an animation ends.
      const wanted = session.tickInterval();
      if (wanted !== interval) {
        interval = wanted;
        scheduleTick();
      }
      // A stream may deliver its first bytes before `connect` has
      // returned it: what the app changed waits for the stream.
      if (!stream) {
        return;
      }
      const message = session.takeMessage();
      if (!message) {
        return;
      }
      const bytes = frame(message);
      written += bytes.length;
      stream.write(bytes);
      if (stream.queued > limits.maxQueued) {
        throw new Error(
          `the host does not read: ${stream.queued} bytes wait for it`,
        );
      }
      watchSending();
    };
    const scheduleTick = () => {
      clearTimeout(tickTimer);
      // A timer cannot wait longer than this: the app is ticked sooner.
      tickTimer =
        interval === undefined
          ? undefined
          : setTimeout(tick, Math.min(interval, MAX_TIMER_MS));
    };
    const tick = () =>
      guarded(() => {
        // While the host has not taken what was sent, the app waits, and
        // then ticks once, not once per missed tick.
        if (!stream || stream.queued === 0) {
          session.tick();
        }
        scheduleTick();
        settle();
      });
    // An app that wakes is ticked once the code that woke it has
    // returned, however often it woke, and what it changed is sent.
    session.onWake(() => {
      wakeTimer ??= setTimeout(() => {
        wakeTimer = undefined;
        guarded(() => {
          session.tick();
          settle();
        });
      }, 0);
    });
    const start = () => {
      started = true;
      clearTimeout(viewportTimer);
      session.start();
    };

    // The host's first message is its viewport. Wait for it so that the
    // first UI is laid out for the right size.
    const viewportTimer = setTimeout(
      () =>
        guarded(() => {
          start();
          settle();
        }),
      limits.viewportTimeoutMs,
    );

    const data = (bytes: Uint8Array) =>
      guarded(() => {
        frames.push(bytes);
        let received = false;
        for (
          let message = frames.nextMessage();
          message;
          message = frames.nextMessage()
        ) {
          received = true;
          try {
            session.handleMessage(message);
          } catch (error) {
            if (!(error instanceof InputError)) {
              throw error;
            }
            console.error(`dropped a message from the host: ${error.message}`);
          }
        }
        if (!received) {
          return;
        }
        if (!started) {
          start();
        }
        settle();
      });

    guarded(() => {
      stream = connect({
        data,
        end: () => finish(),
        error: (reason) => finish({ reason }),
      });
      if (done) {
        // The stream ended while it was opened, before it could be
        // closed.
        stream.close();
        return;
      }
      // What the app changed before there was a stream to write to.
      settle();
    });
  });
}
