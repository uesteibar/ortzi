// The quiet mark at the foot of the rail. It says what the app is connected to, and leaves it.
import { useCallback, useEffect, useRef, useState } from 'react';
import type { Leaving } from '../leaving';
import { markInSight, ReturnSign } from '../ReturnSign';
import { useEscape } from '../useEscape';

export function OrtziMark({ leaving }: { leaving: Leaving }) {
  const [open, setOpen] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLDivElement>(null);

  const close = useCallback(() => setOpen(false), []);
  useEscape(open, () => {
    close();
    button.current?.focus();
  });

  useEffect(() => {
    const node = panel.current;
    const anchor = button.current?.getBoundingClientRect();
    if (!open || !node || !anchor) return;
    node.style.left = `${anchor.right + 12}px`;
    node.style.bottom = `${window.innerHeight - anchor.bottom}px`;
    node.querySelector('button')?.focus();
    const outside = (event: PointerEvent) => {
      const at = event.target as Node;
      if (!node.contains(at) && !button.current?.contains(at)) close();
    };
    window.addEventListener('pointerdown', outside);
    window.addEventListener('resize', close);
    return () => {
      window.removeEventListener('pointerdown', outside);
      window.removeEventListener('resize', close);
    };
  }, [open, close]);

  // The column scrolls, and the mark with it.
  useEffect(() => {
    const seen = new IntersectionObserver(([entry]) => markInSight.set(entry!.isIntersecting), {
      threshold: 1,
    });
    seen.observe(button.current!);
    return () => {
      seen.disconnect();
      markInSight.set(false);
    };
  }, []);

  return (
    <div className="ortzimark">
      <button
        type="button"
        className="ortzibtn"
        ref={button}
        aria-haspopup="dialog"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        Ortzi
      </button>
      <ReturnSign />
      {open && (
        <div className="pop leavepop" ref={panel} role="dialog" aria-label="Ortzi">
          <div className="pop-h">{leaving.demo ? 'Demo' : 'Gateway'}</div>
          {!leaving.demo && <p className="leave-at">{leaving.address}</p>}
          {error && (
            <p className="coreerr" role="alert">
              {error}
            </p>
          )}
          <button
            type="button"
            className="btn btn-s"
            onClick={() => leaving.leave().catch((failure) => setError(String(failure)))}
          >
            {leaving.demo ? 'Leave the demo' : 'Disconnect'}
          </button>
        </div>
      )}
    </div>
  );
}
