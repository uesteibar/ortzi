// Activity below the fold is named at the bottom edge, so that quiet rows never hide it.
import { ArrowDown } from 'lucide-react';
import { useEffect, useState, type RefObject } from 'react';

const KINDS = ['needs', 'work', 'unread'];

interface Below {
  id: string;
  name: string;
  marks: string;
}

function findBelow(list: HTMLElement): Below | null {
  const view = list.getBoundingClientRect();
  if (!view.height) return null;
  for (const group of list.querySelectorAll<HTMLElement>('.grp')) {
    const activity = group.querySelector('.grows[hidden]')
      ? group.querySelector('.gh .mk')
      : group.querySelector('.srow:not([data-mark="none"])');
    if (!activity || activity.getBoundingClientRect().top <= view.bottom - 10) continue;
    const marks = KINDS.filter((k) => group.querySelector(`.srow[data-mark="${k}"]`)).join(' ');
    return { id: group.dataset.project!, name: group.getAttribute('aria-label')!, marks };
  }
  return null;
}

export function scrollToProject(list: HTMLElement, projectId: string, behavior: ScrollBehavior) {
  const group = list.querySelector<HTMLElement>(`.grp[data-project="${CSS.escape(projectId)}"]`);
  if (group) list.scrollTo({ top: group.offsetTop - 2, behavior });
}

export function Jump({ list, filtering }: { list: RefObject<HTMLDivElement | null>; filtering: boolean }) {
  const [below, setBelow] = useState<Below | null>(null);

  useEffect(() => {
    const node = list.current;
    if (!node) return;
    const look = () => {
      const next = findBelow(node);
      setBelow((was) => (JSON.stringify(was) === JSON.stringify(next) ? was : next));
    };
    const changes = new MutationObserver(look);
    changes.observe(node, {
      subtree: true,
      childList: true,
      attributes: true,
      attributeFilter: ['hidden', 'data-mark'],
    });
    const sizes = new ResizeObserver(look);
    sizes.observe(node);
    node.addEventListener('scroll', look, { passive: true });
    look();
    return () => {
      changes.disconnect();
      sizes.disconnect();
      node.removeEventListener('scroll', look);
    };
  }, [list]);

  if (!below || filtering) return null;
  return (
    <button
      type="button"
      className="jump"
      title={`Go to ${below.name}`}
      onClick={() => {
        const still = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
        scrollToProject(list.current!, below.id, still ? 'auto' : 'smooth');
      }}
    >
      <span>{below.name}</span>
      {below.marks
        .split(' ')
        .filter(Boolean)
        .map((kind) => (
          <span key={kind} className={`mk mk-${kind}`} />
        ))}
      <ArrowDown size={13} />
    </button>
  );
}
