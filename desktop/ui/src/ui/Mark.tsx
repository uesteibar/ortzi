// The sign of a conversation where there is no avatar: a session row, a project header, a request.
import type { Mark as MarkValue } from '../core/types';
import { ALONE, centreAlone } from './capsule';
import { Sign } from './Sign';

export const MARK_LABEL: Record<MarkValue, string> = {
  needsYou: 'Needs you',
  working: 'Working',
  unread: 'Unread',
  none: '',
};

export type MarkClass = 'needs' | 'work' | 'unread' | 'none';

/** The mock's names, which the class rules use. */
export const MARK_CLASS: Record<MarkValue, MarkClass> = {
  needsYou: 'needs',
  working: 'work',
  unread: 'unread',
  none: 'none',
};

/** How a sign is read aloud. Idle is not said. */
export const spoken = (mark: MarkValue) =>
  mark === 'none'
    ? ({ 'aria-hidden': true } as const)
    : ({ role: 'img', 'aria-label': MARK_LABEL[mark] } as const);

/** Always in the page, also when idle, so that it can come and go in one movement. */
export function Mark({ mark }: { mark: MarkValue }) {
  const st = MARK_CLASS[mark];
  return (
    <span className="mk" data-st={st} {...spoken(mark)}>
      <Sign st={st} form={ALONE} width={ALONE.width} height={ALONE.height} centre={centreAlone} />
    </span>
  );
}
