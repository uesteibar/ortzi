// The mark of the provider that serves the model. The core names it: this only draws.
import type { ProviderSign } from '../../core/types';

const FOLDER = '../../../../../assets/provider-marks/';

const drawings = import.meta.glob<string>('../../../../../assets/provider-marks/*.svg', {
  query: '?raw',
  import: 'default',
  eager: true,
});

/** Without its `<title>`, which the browser would show as a tooltip. */
const drawing = (mark: string) => drawings[`${FOLDER}${mark}.svg`]?.replace(/<title>.*?<\/title>/, '');

export function ProviderMark({ sign }: { sign: ProviderSign }) {
  const svg = sign.mark && drawing(sign.mark);
  // Whoever shows the mark says the provider's name.
  if (svg)
    return (
      <span
        className="pmark"
        data-mark={sign.mark}
        aria-hidden="true"
        dangerouslySetInnerHTML={{ __html: svg }}
      />
    );
  return (
    <span className="pmark" data-letter={sign.letter} aria-hidden="true">
      <svg viewBox="0 0 24 24">
        <circle cx="12" cy="12" r="10.5" fill="none" stroke="currentColor" strokeWidth="1.75" />
        <text x="12" y="16.4" textAnchor="middle" fontSize="12.5" fontWeight="600" fill="currentColor">
          {sign.letter}
        </text>
      </svg>
    </span>
  );
}
