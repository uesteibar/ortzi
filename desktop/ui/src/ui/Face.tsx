// The bot faces: the picture or the paths the core gives, or else one body shape and two eyes in
// the bot's colour, as docs/design.md draws them.
import { memo } from 'react';
import type { Face as FaceData } from '../core/types';

/** Each body in a box of 40. `round` is the width of the stroke that rounds its corners. */
const BODY: Record<FaceData['shape'], { d: string; round?: number }> = {
  circle: { d: 'M2.5 20a17.5 17.5 0 1 0 35 0a17.5 17.5 0 1 0-35 0Z' },
  squircle: {
    d: 'M14 3h12a11 11 0 0 1 11 11v12a11 11 0 0 1-11 11H14A11 11 0 0 1 3 26V14A11 11 0 0 1 14 3Z',
  },
  pill: { d: 'M15 7h10a13 13 0 0 1 0 26H15a13 13 0 0 1 0-26Z' },
  triangle: { d: 'M20 7 L34.5 32 L5.5 32 Z', round: 5 },
  hexagon: { d: 'M20 5 L33 12.5 L33 27.5 L20 35 L7 27.5 L7 12.5 Z', round: 4 },
  cloud: { d: 'M11 32 a7.5 7.5 0 0 1 -1 -14.9 A9.5 9.5 0 0 1 29 12.5 A7 7 0 0 1 30 32 Z' },
  drop: { d: 'M20 3 C20 3 6 20 6 27 a14 13.5 0 0 0 28 0 C34 20 20 3 20 3 Z' },
};

/** The outline of a body as a CSS mask, to cut a picture to. */
function maskOf(shape: FaceData['shape']) {
  const { d, round = 0 } = BODY[shape];
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40"><path d="${d}" stroke="#000" stroke-width="${round}" stroke-linejoin="round"/></svg>`;
  return `url("data:image/svg+xml,${encodeURIComponent(svg)}")`;
}

const EYE_Y: Record<FaceData['shape'], number> = {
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

export const Face = memo(function Face({ face, size }: { face: FaceData; size: number }) {
  if (face.image) {
    const mask = maskOf(face.shape);
    return (
      <img
        className="face"
        data-shape={face.shape}
        src={face.image}
        alt=""
        width={size}
        height={size}
        draggable={false}
        style={{ maskImage: mask, WebkitMaskImage: mask }}
      />
    );
  }
  if (face.paths.length)
    return (
      <svg className="face" width={size} height={size} viewBox="0 0 100 100" aria-hidden="true">
        {face.paths.map(({ d, fill }, i) => (
          <path key={i} d={d} fill={fill} />
        ))}
      </svg>
    );
  const y = EYE_Y[face.shape];
  const dark = isDark(face.color);
  const eye = dark ? 'rgba(236,228,210,.96)' : 'rgba(0,0,0,.85)';
  const light = dark ? 'rgba(0,0,0,.55)' : 'rgba(255,255,255,.88)';
  const body = BODY[face.shape];
  return (
    <svg
      className="face"
      data-shape={face.shape}
      width={size}
      height={size}
      viewBox="0 0 40 40"
      aria-hidden="true"
    >
      <path
        d={body.d}
        fill={face.color}
        stroke={face.color}
        strokeWidth={body.round ?? 0}
        strokeLinejoin="round"
      />
      <ellipse cx="15.4" cy={y} rx="2.2" ry="2.35" fill={eye} />
      <ellipse cx="24.6" cy={y} rx="2.2" ry="2.35" fill={eye} />
      <circle cx="14.8" cy={y - 0.7} r=".65" fill={light} />
      <circle cx="24" cy={y - 0.7} r=".65" fill={light} />
    </svg>
  );
});
