// Commands: what an app's `update` asks the framework to do, besides
// changing the app's state.

import type { Transition } from "../animation.ts";

declare const brand: unique symbol;

/** Names a scroll view, so that an app made of views can scroll it with
 * a command: the app makes one, keeps it in its state, gives it to the
 * view, and to `Commands.scrollTo`. No two are equal. */
export type ScrollId = number & { readonly [brand]: "ScrollId" };

let nextScrollId = 1;

export const ScrollId = {
  /** Makes an ID that no other scroll view has. */
  create(): ScrollId {
    const id = nextScrollId as ScrollId;
    nextScrollId += 1;
    return id;
  },
};

/**
 * What an app's `update` asks for, besides the new state its `view`
 * describes: work that happens outside the app, such as a timer, which
 * ends in a message, or scrolling, which the display does.
 *
 * The app never holds a timer itself: it asks for one here, and the
 * framework sends the message when it is due. So that a stale message is
 * easy to tell apart, a message for something that may be undone first,
 * such as an animation, can carry which one it is for.
 */
export class Commands<Msg> {
  /** The timers asked for, in order. Only for the library's own use. */
  readonly timers: [delayMs: number, message: Msg][] = [];
  /** The scrolling asked for, in order. Only for the library's own use. */
  readonly scrolls: [
    id: ScrollId,
    offset: number,
    transition: Transition | undefined,
  ][] = [];

  /** Sends `message` to the app after `delayMs` milliseconds, for
   * example when an animation that the display plays is over. */
  after(delayMs: number, message: Msg): void {
    this.timers.push([delayMs, message]);
  }

  /** Scrolls the scroll view whose view has `id` to `offset` logical
   * pixels from its start, within what it can scroll, once the widgets
   * match the new state: the offset can lie in content that this update
   * adds. Where a view is scrolled is not the app's state, so this is
   * how an app moves it. Nothing happens if no scroll view has the ID,
   * or while a finger holds the content. */
  scrollTo(id: ScrollId, offset: number): void {
    this.scrolls.push([id, offset, undefined]);
  }

  /** Like `scrollTo`, but the display moves the content there with
   * `transition`, for example back to the top. Only the transition's
   * duration and easing are used. */
  glideTo(id: ScrollId, offset: number, transition: Transition): void {
    this.scrolls.push([id, offset, transition]);
  }
}
