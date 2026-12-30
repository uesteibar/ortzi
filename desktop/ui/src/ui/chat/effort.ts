import type { Effort } from '../../core/types';

/** The levels that the control offers, in its order. */
export const EFFORT_LEVELS: readonly Effort[] = ['low', 'medium', 'high'];

/** The name of every level: a model can be at one that the control does not offer. */
export const EFFORT_LABEL: Record<Effort, string> = {
  none: 'Off',
  minimal: 'Minimal',
  low: 'Low',
  medium: 'Medium',
  high: 'High',
  xhigh: 'Extra high',
  max: 'Max',
  ultra: 'Ultra',
  persistent: 'Persistent',
};
