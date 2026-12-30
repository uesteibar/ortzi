import type { Effort } from '../../core/types';

/** The name of every level. Which of them a model has is the core's to say. */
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
