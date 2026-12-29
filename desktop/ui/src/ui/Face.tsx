// The bot faces: the picture or the paths the core gives, or else one body shape and two eyes in
// the bot's colour, as docs/design.md draws them.
import { memo, type ReactElement } from 'react';
import type { Face as FaceData } from '../core/types';

const BODY: Record<FaceData['shape'], ReactElement> = {
  circle: <circle cx="20" cy="20" r="17.5" />,
  squircle: <rect x="3" y="3" width="34" height="34" rx="11" />,
  pill: <rect x="2" y="7" width="36" height="26" rx="13" />,
  triangle: <path d="M20 7 L34.5 32 L5.5 32 Z" strokeWidth="5" strokeLinejoin="round" />,
  hexagon: (
    <path
      d="M20 5 L33 12.5 L33 27.5 L20 35 L7 27.5 L7 12.5 Z"
      strokeWidth="4"
      strokeLinejoin="round"
    />
  ),
  cloud: <path d="M11 32 a7.5 7.5 0 0 1 -1 -14.9 A9.5 9.5 0 0 1 29 12.5 A7 7 0 0 1 30 32 Z" />,
  drop: <path d="M20 3 C20 3 6 20 6 27 a14 13.5 0 0 0 28 0 C34 20 20 3 20 3 Z" />,
};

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
  if (face.image)
    return (
      <img
        className="face"
        data-shape={face.shape}
        src={face.image}
        alt=""
        width={size}
        height={size}
        draggable={false}
      />
    );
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
  return (
    <svg
      className="face"
      data-shape={face.shape}
      width={size}
      height={size}
      viewBox="0 0 40 40"
      aria-hidden="true"
    >
      <g fill={face.color} stroke={face.color} strokeWidth="0">
        {BODY[face.shape]}
      </g>
      <ellipse cx="15.4" cy={y} rx="2.2" ry="2.35" fill={eye} />
      <ellipse cx="24.6" cy={y} rx="2.2" ry="2.35" fill={eye} />
      <circle cx="14.8" cy={y - 0.7} r=".65" fill={light} />
      <circle cx="24" cy={y - 0.7} r=".65" fill={light} />
    </svg>
  );
});
