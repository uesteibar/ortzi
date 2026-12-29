import { Pin } from 'lucide-react';

/** Beside the name of a pinned bot. */
export const PinGlyph = () => (
  <span className="pin" role="img" aria-label="Pinned">
    <Pin size={12} />
  </span>
);
