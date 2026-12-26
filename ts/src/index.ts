// The library ViewWire apps are written with.

export type {
  GestureEvent,
  GesturePhase,
  PointerEvent,
  PointerPhase,
  SceneGraphApp,
} from "./app.ts";
export { Keyframes, type Transition } from "./animation.ts";
export * as easing from "./easing.ts";
export {
  GRADIENT_NONE,
  type Gradient,
  type GradientShape,
  type GradientStop,
  LIGHT_NONE,
  type Light,
  SUBTREE_EFFECT_NONE,
  type Shadow,
  type SubtreeEffect,
  lens,
  linearGradient,
  radialGradient,
  shadow,
} from "./effects.ts";
export {
  Deceleration,
  type GestureBinding,
  GestureValue,
  gestureTransition,
} from "./gesture.ts";
export { type IntoSceneGraphApp, intoSceneGraphApp } from "./into.ts";
export { LayerId } from "./layer-id.ts";
export { Look } from "./look.ts";
export type { Props } from "./props.ts";
export {
  type OperationKind,
  SceneProxy,
  type ViewportSize,
} from "./scene-proxy.ts";
export {
  SERVE_LIMITS,
  type ServeLimits,
  serve,
  serveOnStdin,
} from "./serve.ts";
export { InputError, Session } from "./session.ts";
export { Frames, MAX_MESSAGE_LENGTH, MessageTooLong, frame } from "./stream.ts";
export { BlendMode } from "../gen/viewwire/v1/viewwire_pb.js";
export {
  DEFAULT_FONT,
  type Font,
  HorizontalAlignment,
  type Text,
  VerticalAlignment,
} from "./text.ts";
export {
  type Connect,
  type Stream,
  type StreamHandlers,
  connectDescriptor,
} from "./transport.ts";
export { IDENTITY, type Transform } from "./transform.ts";
export {
  type Color,
  type CubicBezier,
  type Rect,
  TRANSPARENT,
  brighter,
  hex,
  rect,
  rgba,
} from "./values.ts";
export { Cx, ImperativeAdapter, type ImperativeApp } from "./widgets/app.ts";
export {
  Button,
  ButtonMut,
  type ButtonOptions,
  type ButtonStyle,
} from "./widgets/button.ts";
export { Commands } from "./widgets/commands.ts";
export { DRAG_SLOP, Drag, type DragChange } from "./widgets/drag.ts";
export {
  Cell,
  Grid,
  GridLayout,
  GridMut,
  type GridOptions,
} from "./widgets/grid.ts";
export { Image, ImageMut } from "./widgets/image.ts";
export { Label, LabelMut, type LabelOptions } from "./widgets/label.ts";
export {
  Align,
  Constraints,
  Insets,
  type Length,
  Size,
  Sizing,
  size,
} from "./widgets/layout.ts";
export {
  Column,
  LinearMut,
  type LinearOptions,
  Row,
  Spacer,
} from "./widgets/linear.ts";
export { Press, type PressChange } from "./widgets/press.ts";
export {
  ScrollId,
  type ScrollOptions,
  ScrollView,
  ScrollViewMut,
} from "./widgets/scroll.ts";
export {
  KNOB_SIZE,
  Slider,
  SliderMut,
  type SliderOptions,
  type SliderStyle,
} from "./widgets/slider.ts";
export { Stack, StackMut, type StackOptions } from "./widgets/stack.ts";
export type { Style } from "./widgets/style.ts";
export {
  Toggle,
  ToggleMut,
  type ToggleOptions,
  type ToggleStyle,
} from "./widgets/toggle.ts";
export { Layers, LayersMut } from "./widgets/layers.ts";
export {
  BURST_MS,
  Particles,
  ParticlesMut,
  type ParticlesOptions,
} from "./widgets/particles.ts";
export { type WidgetClass, Widgets } from "./widgets/tree.ts";
export { type App, ViewAdapter, unreachable } from "./widgets/view-adapter.ts";
export {
  Element,
  type ElementOptions,
  InCell,
  type Key,
  Keyed,
  View,
  element,
} from "./widgets/view.ts";
export {
  type Borrowed,
  type CellOf,
  type Editor,
  EventCx,
  LayoutCx,
  type Response,
  type Widget,
  type WidgetId,
  WidgetMut,
  type WidgetPointer,
  type WidgetRef,
  type WidgetView,
} from "./widgets/widget.ts";
