// The quiet mark at the foot of the rail. It opens Settings.
import { useEffect, useRef } from 'react';
import { chord } from '../keys';
import { markInSight, ReturnSign } from '../ReturnSign';
import { settings } from '../screen';

export function OrtziMark() {
  const open = settings.use();
  const button = useRef<HTMLButtonElement>(null);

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
        title={`Settings (${chord(',')})`}
        onClick={() => settings.set(true)}
      >
        Ortzi
      </button>
      <ReturnSign />
    </div>
  );
}
