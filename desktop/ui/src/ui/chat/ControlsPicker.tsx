// The composer's one drop-down: a card with the level in use, its slider and the model. The models
// and the approvals are pages of it, and a choice there goes back to the card. It stays open while
// he chooses.
import { ChevronRight } from 'lucide-react';
import {
  type Ref,
  useEffectEvent,
  useImperativeHandle,
  useLayoutEffect,
  useRef,
  useState,
} from 'react';
import { createPortal } from 'react-dom';
import type { Approval, Approvals, Effort, ModelOption } from '../../core/types';
import { DROPS, EASE_OUT, reducedMotion, useLeave } from '../motion';
import { useEscape } from '../useEscape';
import { ApprovalsPage } from './ApprovalsPage';
import { EFFORT_LABEL } from './effort';
import { EffortSlider, useLevel } from './EffortSlider';
import { ModelsPage } from './ModelsPage';
import { useByChip } from './useByChip';

/** A part of the drop-down, each with its key. */
export type Section = 'model' | 'effort' | 'approvals';

type Page = 'card' | 'models' | 'approvals';
const PAGE_OF: Record<Section, Page> = { model: 'models', effort: 'card', approvals: 'approvals' };

const PAGE_MS = 200;

/** Where ⇥ stops. A group of choices is one place. */
const STOPS = 'input, [role="slider"], button:not([tabindex="-1"])';

export interface Controls {
  /** Gives the keys to a part. `false` when it has them already, or is not there. */
  show(section: Section): boolean;
}

interface Props {
  ref: Ref<Controls>;
  anchor: HTMLElement;
  /** The part that it opens on. */
  section: Section;
  /** `null` in the draft of a new session, which is for `botId`. */
  conversationId: string | null;
  botId: string | undefined;
  /** The model in use, its effort and the levels that it has. */
  modelId: string;
  modelName: string;
  effort: Effort;
  levels: Effort[];
  /** `null` until the settings are read. */
  approvals: Approvals | null | undefined;
  /** What the composer says above its field, which the drop-down covers. */
  asked: string | undefined;
  said: string | undefined;
  onConfirm(): void;
  onUse(model: ModelOption): void;
  /** `false` when the level was refused. */
  onLevel(level: Effort): Promise<boolean>;
  onApproval(choice: Approval): void;
  onClose(): void;
}

export function ControlsPicker(props: Props) {
  const { ref, anchor, section, conversationId, botId, modelId, modelName, effort, levels } = props;
  const { approvals, asked, said, onConfirm, onUse, onLevel, onApproval, onClose } = props;
  const [page, setPage] = useState<Page>(PAGE_OF[section]);
  /** Esc goes back to the card once he has seen it. */
  const [seenCard, setSeenCard] = useState(page === 'card');
  /** The part that has the keys when its page shows. */
  const [part, setPart] = useState(section);
  // The settings are gone with the connection.
  if (page === 'approvals' && !approvals) setPage('card');
  if (page === 'card' && !seenCard) setSeenCard(true);

  const at = useLevel(`${conversationId} ${modelId}`, effort, onLevel);
  const named = levels.length > 0;
  const slides = levels.length > 1;
  const hasApprovals = !!approvals;
  const element = useByChip(anchor);
  const leaves = useLeave(DROPS, () => true, element);

  /** A part of the page on screen. */
  const find = (wanted: Section) =>
    element.current!.querySelector<HTMLElement>(`[data-section="${wanted}"]`);

  /** Shows a page and gives the keys to a part of it. */
  const go = (to: Page, wanted: Section) => {
    at.settle();
    setPage(to);
    setPart(wanted);
  };
  const back = () => go('card', page === 'models' ? 'model' : 'approvals');
  useEscape(true, () => (page !== 'card' && seenCard ? back() : onClose()));

  useImperativeHandle(ref, () => ({
    show(wanted) {
      if (PAGE_OF[wanted] !== page) {
        go(PAGE_OF[wanted], wanted);
        return true;
      }
      const place = find(wanted);
      const group = place?.closest('[role="radiogroup"]') ?? place;
      if (!place || group!.contains(document.activeElement)) return false;
      place.focus();
      return true;
    },
  }));

  // On a card without a slider the model stands in for it.
  const focusPart = useEffectEvent(() => (find(part) ?? find('model'))?.focus());
  const standsIn = useEffectEvent(
    () => part === 'effort' && document.activeElement === find('model'),
  );
  useLayoutEffect(() => focusPart(), [page, part]);
  // What had the keys can go away: a slider with its model, "Use it" with its question.
  useLayoutEffect(() => {
    if (document.activeElement === document.body) focusPart();
  });
  // The model that he took is in use a moment later. Its slider takes the keys then.
  useLayoutEffect(() => {
    if (slides && standsIn()) focusPart();
  }, [slides]);

  /** Its height at rest, and the change of it that runs. */
  const height = useRef<number>(undefined);
  const growing = useRef<Animation>(undefined);
  useLayoutEffect(() => {
    const node = element.current!;
    const was = growing.current?.playState === 'running' ? node.offsetHeight : height.current;
    growing.current?.cancel();
    const is = node.offsetHeight;
    height.current = is;
    if (was === undefined || was === is || reducedMotion()) return;
    growing.current = node.animate([{ height: `${was}px` }, { height: `${is}px` }], {
      duration: PAGE_MS,
      easing: EASE_OUT,
    });
  }, [element, page, named, slides, hasApprovals, asked, said]);

  /** ⇥ goes from part to part. Nothing behind the drop-down takes the focus. */
  const onTab = (event: React.KeyboardEvent) => {
    if (event.key !== 'Tab') return;
    event.preventDefault();
    const stops = [...element.current!.querySelectorAll<HTMLElement>(STOPS)];
    const now = stops.findIndex((stop) => {
      const group = stop.closest('[role="radiogroup"]') ?? stop;
      return group.contains(document.activeElement);
    });
    const step = event.shiftKey ? -1 : 1;
    stops[(now + step + stops.length) % stops.length]!.focus();
  };

  return createPortal(
    <>
      <div className="scrim" onClick={onClose} />
      <div
        className="pop"
        data-kind="controls"
        data-page={page}
        data-typing=""
        ref={leaves}
        role="dialog"
        aria-label="Model, effort and approvals"
        // A press must not take the focus, and the keys with it, from where they are.
        onMouseDown={(e) => !(e.target instanceof HTMLInputElement) && e.preventDefault()}
        onKeyDown={onTab}
      >
        {(asked || said) && (
          // The composer says these to a screen reader: here they are only shown.
          <div className="pm-notes">
            {asked && (
              <div className="cnote cask">
                <p>{asked}</p>
                <button
                  type="button"
                  className="qbtn"
                  onClick={() => {
                    // A level that waits is for the model that he leaves.
                    at.settle();
                    onConfirm();
                  }}
                >
                  Use it
                </button>
              </div>
            )}
            {said && <p className="cnote">{said}</p>}
          </div>
        )}
        {page === 'card' && (
          <div className="cpage cc">
            <div className="cc-head">
              {named && (
                <p className="cc-level" key={at.level}>
                  {EFFORT_LABEL[at.level]}
                </p>
              )}
              <button
                type="button"
                className="cc-model"
                data-section="model"
                data-alone={!named || undefined}
                onClick={() => go('models', 'model')}
              >
                <span className="cut">{modelName}</span>
                <ChevronRight size={13} />
              </button>
            </div>
            {slides && <EffortSlider levels={levels} at={at} onEnter={onClose} />}
            {approvals && (
              <button
                type="button"
                className="cc-ask"
                data-section="approvals"
                onClick={() => go('approvals', 'approvals')}
              >
                <span className="cc-k cut">{approvals.title}</span>
                <span className="cc-v">
                  {approvals.rows.find((row) => row.choice === approvals.current)?.label}
                </span>
                <ChevronRight size={14} />
              </button>
            )}
          </div>
        )}
        {page === 'models' && (
          <ModelsPage
            conversationId={conversationId}
            botId={botId}
            modelId={modelId}
            effort={effort}
            onUse={(model) => {
              onUse(model);
              go('card', 'effort');
            }}
            onBack={seenCard ? back : undefined}
          />
        )}
        {page === 'approvals' && approvals && (
          <ApprovalsPage
            approvals={approvals}
            onTake={(choice) => {
              onApproval(choice);
              go('card', 'approvals');
            }}
            onBack={back}
          />
        )}
      </div>
    </>,
    document.body,
  );
}
