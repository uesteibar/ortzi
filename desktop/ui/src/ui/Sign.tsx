// The drawing of the sign, on an avatar and alone. `capsule.ts` has its form and its movement.
import { type ReactNode, useLayoutEffect, useRef, useState } from 'react';
import {
  capsule,
  type Form,
  GAP_PX,
  move,
  type Moving,
  part,
  type Part,
  PARTS,
  stop,
  UNIT,
} from './capsule';
import type { MarkClass } from './Mark';
import { useReducedMotion } from './motion';

/** A dot is drawn in a box of this size, so that the box stands on whole pixels. */
const DOT_BOX_PX = 4;
const DOT_RADIUS = 1.6;
const STEM = 'M-1.35 -3.7a1.35 1.35 0 0 1 2.7 0L.85 .9a.85 .85 0 0 1 -1.7 0Z';

interface Props {
  st: MarkClass;
  form: Form;
  /** Of the drawing. */
  width: number;
  height: number;
  /** Of the circle of "needs you", in the drawing. */
  centre: { x: number; y: number };
  /** What the sign stands on, given the hole to cut in it. */
  children?: (hole: ReactNode) => ReactNode;
}

export function Sign({ st, form, width, height, centre, children }: Props) {
  const still = useReducedMotion();
  const cap = useRef<SVGRectElement>(null);
  const hole = useRef<SVGRectElement>(null);
  const parts = useRef<Partial<Record<Part, SVGSVGElement | null>>>({});
  const shown = useRef(st);
  // The colour is that of the last state with a sign, so that it stays while the capsule goes.
  const [tone, setTone] = useState(st);
  if (st !== 'none' && tone !== st) setTone(st);

  const boxOf = (name: Part) => (name === 'stem' ? form.height : DOT_BOX_PX);
  const place = (name: Part, state: MarkClass) => {
    const { x, y, scale, opacity } = part(name, state, form);
    const half = boxOf(name) / 2;
    return {
      translate: `${centre.x + x - half}px ${centre.y + y - half}px`,
      scale,
      opacity: String(opacity),
    };
  };

  const moving = () => {
    const all: Moving[] = [];
    const rect = (element: Element | null, gap: number) => {
      if (!element) return;
      const rest = (state: MarkClass) =>
        Object.fromEntries(
          Object.entries(capsule(state, form, gap)).map(([key, value]) => [key, `${value}px`]),
        );
      all.push({ element, rest });
    };
    rect(cap.current, 0);
    rect(hole.current, GAP_PX);
    PARTS.forEach((name, at) => {
      const element = parts.current[name];
      const dot = name === 'stem' ? undefined : at;
      if (element) all.push({ element, dot, rest: (state) => place(name, state) });
    });
    return all;
  };

  useLayoutEffect(() => {
    const from = shown.current;
    shown.current = st;
    if (from !== st || st === 'work') move(moving(), from, st, still);
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the size of a sign never changes
  }, [st, still]);
  // An endless animation of an element that is gone would stay in memory.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  useLayoutEffect(() => () => stop(moving()), []);

  const at = `translate(${centre.x} ${centre.y})`;
  return (
    <>
      <svg width={width} height={height} viewBox={`0 0 ${width} ${height}`} aria-hidden="true">
        {children?.(
          <g transform={at}>
            <rect ref={hole} {...capsule(st, form, GAP_PX)} />
          </g>,
        )}
        <g transform={at}>
          <rect ref={cap} className="capsule" data-tone={tone} {...capsule(st, form)} />
        </g>
      </svg>
      {PARTS.map((name) => {
        const side = boxOf(name);
        const units = name === 'stem' ? UNIT : DOT_BOX_PX;
        return (
          <svg
            key={name}
            ref={(element) => void (parts.current[name] = element)}
            className="capsule-part"
            data-tone={tone}
            style={place(name, st)}
            width={side}
            height={side}
            viewBox={`${-units / 2} ${-units / 2} ${units} ${units}`}
            aria-hidden="true"
          >
            {name === 'stem' ? <path d={STEM} /> : <circle r={(DOT_RADIUS * form.height) / UNIT} />}
          </svg>
        );
      })}
    </>
  );
}
