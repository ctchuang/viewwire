// What the display shows a layer as while a pointer is on it.

import type { MessageInitShape } from "@bufbuild/protobuf";
import type { LookSchema } from "../gen/viewwire/v1/viewwire_pb.js";
import {
  type Transition,
  checkTransition,
  playsOnceAtOnce,
} from "./animation.ts";
import { type Props, isLook, propsMessage } from "./props.ts";

/** What the display shows a layer as, by itself, while a pointer hovers
 * over it or presses it: values shown on top of the layer's own, and the
 * transitions to and from them. See `SceneProxy.setLooks`. */
export class Look {
  readonly props: Props;
  readonly enter: Transition;
  readonly exit: Transition;

  /**
   * Shows `props`, fading to them with `enter` when the state begins and
   * back with `exit` when it ends.
   *
   * Throws if `props` sets anything other than opacity, background color,
   * text color, transform, and shadow, or a transition has a delay,
   * repeats, or reverses.
   */
  constructor(props: Props, enter: Transition, exit: Transition) {
    if (!isLook(props)) {
      throw new Error(
        "a look sets only opacity, background color, text color, transform, and shadow",
      );
    }
    for (const transition of [enter, exit]) {
      checkTransition(transition);
      if (!playsOnceAtOnce(transition)) {
        throw new Error("a look's transitions play once, without a delay");
      }
    }
    this.props = props;
    this.enter = enter;
    this.exit = exit;
  }
}

/** The look as the protocol carries it. */
export function lookMessage(look: Look): MessageInitShape<typeof LookSchema> {
  return {
    properties: propsMessage(look.props),
    enterMs: look.enter.durationMs,
    enterEasing: look.enter.easing,
    exitMs: look.exit.durationMs,
    exitEasing: look.exit.easing,
  };
}
