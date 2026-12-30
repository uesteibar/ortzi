// The quiet line at the foot of the bots, while there is a newer release.
import { ArrowDownToLine } from 'lucide-react';
import { openOffer, updates } from '../../update/store';

export function UpdateLine({ rail }: { rail: boolean }) {
  const { offer, later } = updates.use();
  if (!offer || later) return null;
  const says = `Update available · ${offer.version}`;
  return (
    <button
      type="button"
      className={rail ? 'ib updateline' : 'updateline'}
      aria-label={says}
      title={rail ? says : undefined}
      aria-haspopup="dialog"
      onClick={() => void openOffer()}
    >
      {rail ? <ArrowDownToLine size={15} /> : says}
    </button>
  );
}
