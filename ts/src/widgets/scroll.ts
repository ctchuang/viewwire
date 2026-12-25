// Scroll views: a part of some content, which the display scrolls.

declare const brand: unique symbol;

/** Names a scroll view, so that an app made of views can scroll it with
 * a command: the app makes one, keeps it in its state, gives it to the
 * view as its `id`, and to `Commands.scrollTo`. No two are equal. */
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
