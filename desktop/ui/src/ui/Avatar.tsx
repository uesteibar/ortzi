// A bot's picture with the sign of its state in a cut at the lower right corner. The picture is
// trimmed and cut, and never drawn on or changed.
import { memo, type ReactNode, useId } from 'react';
import type { Face, Mark } from '../core/types';
import { centreOn, formFor } from './capsule';
import { MARK_CLASS, spoken } from './Mark';
import { fit, type Picture, usePicture } from './picture';
import { Sign } from './Sign';

/** Corners of a picture without transparency, as a part of its size. */
const CORNER = 0.275;

/** The picture without what the mask leaves out: its corners, and the hole for the sign. */
function Art({ picture, size, hole }: { picture: Picture; size: number; hole?: ReactNode }) {
  const mask = useId();
  const { image, visible } = fit(picture, size);
  const cut = hole !== undefined || picture.opaque;
  return (
    <>
      {cut && (
        <mask id={mask} maskUnits="userSpaceOnUse" x="0" y="0" width={size} height={size}>
          {picture.opaque ? (
            <rect {...visible} rx={Math.min(visible.width, visible.height) * CORNER} fill="#fff" />
          ) : (
            <rect width={size} height={size} fill="#fff" />
          )}
          {hole}
        </mask>
      )}
      <g mask={cut ? `url(#${mask})` : undefined}>
        <image href={picture.src} {...image} preserveAspectRatio="none" />
      </g>
    </>
  );
}

interface Props {
  face: Face;
  size: number;
  /** The state of its bot chat. An avatar of less than 30 px shows none. */
  mark?: Mark;
}

export const Avatar = memo(function Avatar({ face, size, mark = 'none' }: Props) {
  const picture = usePicture(face);
  const form = formFor(size);
  const art = (hole?: ReactNode) => picture && <Art picture={picture} size={size} hole={hole} />;
  return (
    <span
      className="face"
      data-st={MARK_CLASS[mark]}
      style={{ width: size, height: size }}
      {...spoken(form ? mark : 'none')}
    >
      {form ? (
        // Another size is another sign: nothing moves from one to the other.
        <Sign
          key={size}
          st={MARK_CLASS[mark]}
          form={form}
          width={size}
          height={size}
          centre={centreOn(size, form)}
        >
          {art}
        </Sign>
      ) : (
        <svg width={size} height={size} viewBox={`0 0 ${size} ${size}`} aria-hidden="true">
          {art()}
        </svg>
      )}
    </span>
  );
});
