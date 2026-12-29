import type { Mark as MarkValue } from '../core/types';

export const MARK_LABEL: Record<MarkValue, string> = {
  needsYou: 'Needs you',
  working: 'Working',
  unread: 'Unread',
  none: '',
};

/** The mock's names, which the class rules use. */
export const MARK_CLASS: Record<MarkValue, string> = {
  needsYou: 'needs',
  working: 'work',
  unread: 'unread',
  none: 'none',
};

export function Mark({ mark }: { mark: MarkValue }) {
  if (mark === 'none') return <span className="mk mk-none" aria-hidden="true" />;
  return (
    <span className={`mk mk-${MARK_CLASS[mark]}`} role="img" aria-label={MARK_LABEL[mark]} />
  );
}
