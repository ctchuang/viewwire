// Checks that the app sends only values the display accepts.
//
// The display rejects a whole transaction for one invalid value, and
// `SceneProxy` has already recorded the transaction by then, so the app
// and the display fall out of step until the display reconnects. Catching
// the value where the app makes it, with a message that names it, is far
// easier to debug. The limits follow the Validation section of
// docs/protocol.md; the display stays the authority.

import type {
  Color,
  Gradient,
  LayerProperties,
  Light,
  Text,
} from "../gen/viewwire/v1/viewwire_pb.js";

const MAX_MAGNITUDE = 1e6;
const MAX_COLOR_COMPONENT = 16;
const MAX_SHADOW_RADIUS = 1000;
const MAX_LIGHT_STRENGTH = 10;
const MAX_SHININESS = 1000;
const MAX_GRADIENT_STOPS = 8;
const MAX_LENS_STRENGTH = 0.9;
const MAX_TEXT_BYTES = 4096;
const MAX_FAMILY_BYTES = 64;
const MAX_FONT_SIZE = 1024;
const MAX_FONT_WEIGHT = 1000;
const MAX_IMAGE_URL_BYTES = 2048;

/** Throws if `props` holds a value the display would reject. */
export function checkProps(props: LayerProperties): void {
  const frame = props.frame;
  if (frame) {
    numbers("frame", [frame.x, frame.y, frame.width, frame.height]);
    if (!(frame.width >= 0 && frame.height >= 0)) {
      throw new Error(
        `frame ${frame.x}, ${frame.y}, ${frame.width} by ${frame.height} has a negative size`,
      );
    }
  }
  if (props.opacity !== undefined) {
    within("opacity", props.opacity, 0, 1);
  }
  if (props.backgroundColor) {
    color("background color", props.backgroundColor);
  }
  if (props.textColor) {
    color("text color", props.textColor);
  }
  if (props.text) {
    text(props.text);
  }
  const t = props.transform;
  if (t) {
    numbers("transform", [
      t.translateX,
      t.translateY,
      t.translateZ,
      t.rotateX,
      t.rotateY,
      t.rotateZ,
      t.scaleX ?? 1,
      t.scaleY ?? 1,
      t.anchorX ?? 0.5,
      t.anchorY ?? 0.5,
    ]);
  }
  if (props.childPerspective !== undefined) {
    within("child perspective", props.childPerspective, 0, MAX_MAGNITUDE);
  }
  const shadow = props.shadow;
  if (shadow) {
    numbers("shadow offset", [shadow.offsetX, shadow.offsetY]);
    within("shadow radius", shadow.radius, 0, MAX_SHADOW_RADIUS);
    if (shadow.color) {
      color("shadow color", shadow.color);
    }
  }
  if (props.childLight) {
    light(props.childLight);
  }
  if (props.cornerRadius !== undefined) {
    within("corner radius", props.cornerRadius, 0, MAX_MAGNITUDE);
  }
  if (props.backgroundGradient) {
    gradient(props.backgroundGradient);
  }
  const effect = props.subtreeEffect?.kind;
  if (effect?.case === "lens") {
    const lens = effect.value;
    within("lens strength", lens.strength, 0, MAX_LENS_STRENGTH);
    for (const radius of [lens.radiusX, lens.radiusY]) {
      if (radius !== undefined) {
        within("lens radius", radius, 0, 1);
      }
    }
  }
  if (props.backgroundImage) {
    const path = props.backgroundImage.url;
    // Only visible ASCII characters, which are one byte each, and no
    // backslash.
    const valid =
      path === "" ||
      (path.startsWith("/") &&
        !path.startsWith("//") &&
        path.length <= MAX_IMAGE_URL_BYTES &&
        /^[\x21-\x5b\x5d-\x7e]*$/.test(path));
    if (!valid) {
      throw new Error(
        `background image ${JSON.stringify(path)} is not a path on the session's origin`,
      );
    }
  }
}

function numbers(what: string, values: readonly number[]): void {
  for (const value of values) {
    if (!(Number.isFinite(value) && Math.abs(value) <= MAX_MAGNITUDE)) {
      throw new Error(
        `${what} has ${value}, which is not finite or above ${MAX_MAGNITUDE} in magnitude`,
      );
    }
  }
}

function within(what: string, value: number, min: number, max: number): void {
  // Written so that NaN fails.
  if (!(value >= min && value <= max)) {
    throw new Error(`${what} is ${value}, outside ${min} to ${max}`);
  }
}

function color(what: string, color: Color): void {
  for (const component of [color.red, color.green, color.blue]) {
    within(what, component, 0, MAX_COLOR_COMPONENT);
  }
  within(what, color.alpha, 0, 1);
}

/** The length of `text` in UTF-8. */
function byteLength(text: string): number {
  return new TextEncoder().encode(text).length;
}

function text(text: Text): void {
  // UTF-8 has at least as many bytes as a string has code units, and at
  // most three times as many, so most texts need not be encoded.
  const units = text.content.length;
  if (units > MAX_TEXT_BYTES || units * 3 > MAX_TEXT_BYTES) {
    const bytes = byteLength(text.content);
    if (bytes > MAX_TEXT_BYTES) {
      throw new Error(
        `text of ${bytes} bytes is longer than ${MAX_TEXT_BYTES}`,
      );
    }
  }
  const font = text.font;
  if (!font) {
    return;
  }
  // The characters allowed are one byte each.
  if (
    font.family.length > MAX_FAMILY_BYTES ||
    !/^[A-Za-z0-9 -]*$/.test(font.family)
  ) {
    throw new Error(
      `font family ${JSON.stringify(font.family)} is too long or has a character other than ASCII letters, digits, spaces, and hyphens`,
    );
  }
  within("font size", font.size, 0, MAX_FONT_SIZE);
  // The protocol carries the weight as an unsigned integer.
  if (!Number.isInteger(font.weight) || font.weight < 0) {
    throw new Error(`font weight ${font.weight} is not a whole number`);
  }
  if (font.weight > MAX_FONT_WEIGHT) {
    throw new Error(`font weight ${font.weight} is above ${MAX_FONT_WEIGHT}`);
  }
}

function light(light: Light): void {
  numbers("light direction", [
    light.directionX,
    light.directionY,
    light.directionZ,
  ]);
  const strengths: [string, number | undefined][] = [
    ["light diffuse", light.diffuse],
    ["light ambient", light.ambient],
    ["light specular", light.specular],
  ];
  for (const [what, strength] of strengths) {
    if (strength !== undefined) {
      within(what, strength, 0, MAX_LIGHT_STRENGTH);
    }
  }
  if (light.shininess !== undefined) {
    within("light shininess", light.shininess, 1, MAX_SHININESS);
  }
  if (light.highlightBrightness !== undefined) {
    const brightness = light.highlightBrightness;
    within("light highlight brightness", brightness, 1, MAX_COLOR_COMPONENT);
  }
}

function gradient(gradient: Gradient): void {
  if (gradient.stops.length > MAX_GRADIENT_STOPS) {
    throw new Error(
      `a gradient has ${gradient.stops.length} stops, more than ${MAX_GRADIENT_STOPS}`,
    );
  }
  const shape = gradient.shape;
  if (shape.case === "linear") {
    const linear = shape.value;
    numbers("gradient", [
      linear.startX,
      linear.startY,
      linear.endX,
      linear.endY,
    ]);
  } else if (shape.case === "radial") {
    const radial = shape.value;
    numbers("gradient center", [radial.centerX, radial.centerY]);
    within("gradient radius", radial.radiusX, 0, MAX_MAGNITUDE);
    within("gradient radius", radial.radiusY, 0, MAX_MAGNITUDE);
  }
  let previous = 0;
  for (const stop of gradient.stops) {
    within("gradient stop position", stop.position, previous, 1);
    previous = stop.position;
    if (stop.color) {
      color("gradient stop color", stop.color);
    }
  }
}
