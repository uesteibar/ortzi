// A bot's face as one sealed picture. The core gives it as an image, as paths or as a flat shape.
// Past this file they are all a picture, with the box of what is visible in it.
import { useEffect, useMemo, useState, useSyncExternalStore } from 'react';
import type { Face } from '../core/types';
import { useContent, useUnread } from './content';

export interface Picture extends Measured {
  src: string;
}

/** What is read once of a picture, and holds for its content wherever it is shown. */
interface Measured {
  width: number;
  height: number;
  /** What is visible, in the units of `width` and `height`. */
  box: Box;
  /** No part of it is transparent: it gets round corners. */
  opaque: boolean;
}

interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** The longer side of what is visible, as a part of the avatar. */
const FIT = 0.95;
/** Alpha over this is visible. */
const VISIBLE = 0.16 * 255;
/** Alpha under this is transparent. A little under full: scaling a picture can take some off. */
const FULL = 0.98 * 255;
/** A picture is measured with its longer side at this size. */
const SAMPLE_PX = 200;

const BODY: Record<Face['shape'], string> = {
  circle: '<circle cx="20" cy="20" r="17.5"/>',
  squircle: '<rect x="3" y="3" width="34" height="34" rx="11"/>',
  pill: '<rect x="2" y="7" width="36" height="26" rx="13"/>',
  triangle: '<path d="M20 7 L34.5 32 L5.5 32 Z" stroke-width="5" stroke-linejoin="round"/>',
  hexagon:
    '<path d="M20 5 L33 12.5 L33 27.5 L20 35 L7 27.5 L7 12.5 Z" stroke-width="4" stroke-linejoin="round"/>',
  cloud: '<path d="M11 32 a7.5 7.5 0 0 1 -1 -14.9 A9.5 9.5 0 0 1 29 12.5 A7 7 0 0 1 30 32 Z"/>',
  drop: '<path d="M20 3 C20 3 6 20 6 27 a14 13.5 0 0 0 28 0 C34 20 20 3 20 3 Z"/>',
};

const EYE_Y: Record<Face['shape'], number> = {
  circle: 17.2,
  squircle: 17.2,
  pill: 18.4,
  triangle: 24.4,
  hexagon: 17.6,
  cloud: 22,
  drop: 24.6,
};

// A near-black body takes warm light eyes instead of dark ones.
function isDark(color: string) {
  const [r, g, b] = [1, 3, 5].map((at) => parseInt(color.slice(at, at + 2), 16)) as [
    number,
    number,
    number,
  ];
  return 0.2126 * r + 0.7152 * g + 0.0722 * b < 70;
}

function shapeParts({ shape, color }: Face) {
  const y = EYE_Y[shape];
  const dark = isDark(color);
  const eye = dark ? 'rgba(236,228,210,.96)' : 'rgba(0,0,0,.85)';
  const light = dark ? 'rgba(0,0,0,.55)' : 'rgba(255,255,255,.88)';
  return `<g fill="${color}" stroke="${color}" stroke-width="0">${BODY[shape]}</g>
<ellipse cx="15.4" cy="${y}" rx="2.2" ry="2.35" fill="${eye}"/>
<ellipse cx="24.6" cy="${y}" rx="2.2" ry="2.35" fill="${eye}"/>
<circle cx="14.8" cy="${y - 0.7}" r=".65" fill="${light}"/>
<circle cx="24" cy="${y - 0.7}" r=".65" fill="${light}"/>`;
}

// A `data:` URL and not a `blob:` one: the app allows no other picture than its own and these.
const svg = (side: number, parts: string) =>
  `data:image/svg+xml,${encodeURIComponent(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${side}" height="${side}" viewBox="0 0 ${side} ${side}">${parts}</svg>`,
  )}`;

const sources = new WeakMap<Face, string>();

/** The picture of a face that comes as paths or as a shape. */
function drawn(face: Face): string {
  let source = sources.get(face);
  if (source === undefined) {
    source = face.paths.length
      ? svg(100, face.paths.map(({ d, fill }) => `<path d="${d}" fill="${fill}"/>`).join(''))
      : svg(40, shapeParts(face));
    sources.set(face, source);
  }
  return source;
}

/** The box of the visible pixels, and whether every pixel is full. */
function read({ data, width, height }: ImageData) {
  let [left, top, right, bottom] = [width, height, 0, 0];
  let opaque = true;
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const alpha = data[(y * width + x) * 4 + 3]!;
      if (alpha < FULL) opaque = false;
      if (alpha <= VISIBLE) continue;
      left = Math.min(left, x);
      right = Math.max(right, x + 1);
      top = Math.min(top, y);
      bottom = Math.max(bottom, y + 1);
    }
  }
  return { left, top, right, bottom, opaque };
}

function measure(image: HTMLImageElement): Measured {
  const { naturalWidth: width, naturalHeight: height } = image;
  const scale = SAMPLE_PX / Math.max(width, height);
  const canvas = document.createElement('canvas');
  canvas.width = Math.max(1, Math.round(width * scale));
  canvas.height = Math.max(1, Math.round(height * scale));
  const context = canvas.getContext('2d', { willReadFrequently: true })!;
  context.drawImage(image, 0, 0, canvas.width, canvas.height);
  const seen = read(context.getImageData(0, 0, canvas.width, canvas.height));
  if (seen.right === 0) return whole(width, height);
  const [sx, sy] = [width / canvas.width, height / canvas.height];
  const box = {
    x: seen.left * sx,
    y: seen.top * sy,
    width: (seen.right - seen.left) * sx,
    height: (seen.bottom - seen.top) * sy,
  };
  return { width, height, box, opaque: seen.opaque };
}

/** A picture with nothing to measure in it. */
const whole = (width = 1, height = 1): Measured => ({
  width,
  height,
  box: { x: 0, y: 0, width, height },
  opaque: false,
});

/** By the id of a picture, or by a drawn one itself: a bot in five lists is measured once. */
const known = new Map<string, Measured>();
const asked = new Set<string>();
const listeners = new Set<() => void>();

function ask(key: string, src: string) {
  if (asked.has(key)) return;
  asked.add(key);
  const image = new Image();
  const keep = (measured: Measured) => {
    known.set(key, measured);
    for (const listener of listeners) listener();
  };
  image.onload = () => keep(measure(image));
  image.onerror = () => keep(whole());
  image.src = src;
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

/**
 * `null` until the picture is read and measured. A new picture takes the place of the old one only
 * then. A picture that cannot be read gives way to the drawn face: what stood there before can be
 * another bot's.
 */
export function usePicture(face: Face): Picture | null {
  const content = useContent(face.image, face);
  const unread = useUnread(face.image);
  const image = unread ? null : face.image;
  const src = image === null ? drawn(face) : content;
  const key = image ?? drawn(face);
  const measured = useSyncExternalStore(subscribe, () => known.get(key) ?? null);
  const now = useMemo(
    () => (measured && src !== null ? { ...measured, src } : null),
    [measured, src],
  );
  const [last, setLast] = useState(now);
  useEffect(() => {
    if (src !== null) ask(key, src);
  }, [key, src]);
  if (now && now !== last) setLast(now);
  return now ?? last;
}

/** Where the picture stands in an avatar of `size`: what is visible is centred and fills it. */
export function fit({ width, height, box }: Picture, size: number) {
  const scale = (size * FIT) / Math.max(box.width, box.height);
  const place = (part: Box) => ({
    x: size / 2 + (part.x - box.x - box.width / 2) * scale,
    y: size / 2 + (part.y - box.y - box.height / 2) * scale,
    width: part.width * scale,
    height: part.height * scale,
  });
  return { image: place({ x: 0, y: 0, width, height }), visible: place(box) };
}
