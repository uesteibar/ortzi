// What waits for him, docked above the composer so that it cannot scroll away: a grey tray with the
// title and the sign, a white sheet and the buttons. The sheet of a tall card scrolls, and what
// answers it stays in sight. A press on the title row folds the card to that row.
import { Check, ChevronDown, ChevronRight } from 'lucide-react';
import { useState, type ReactNode } from 'react';
import type { ApprovalDecision, Request } from '../../core/types';
import { useCore, useCoreStore } from '../core';
import { since } from '../format';
import { chord } from '../keys';
import { Mark } from '../Mark';
import { useNow } from '../useNow';
import { LoginFields, SecretFields } from './RequestFields';

type Of<T extends Request['type']> = { conversationId: string; request: Extract<Request, { type: T }> };

const NAME: Record<Request['type'], string> = {
  approval: 'Approval',
  question: 'Question',
  secret: 'Request',
  login: 'Request',
  unsupported: 'Request',
};

function Actions({ conversationId, request }: Of<'approval'>) {
  const store = useCoreStore();
  const decide = (decision: ApprovalDecision) =>
    void store.send({
      method: 'answerApproval',
      params: { conversationId, requestId: request.id, decision },
    });
  const offers = (decision: ApprovalDecision) => request.choices.includes(decision);
  return (
    <div className="req-act">
      {offers('allowOnce') && (
        <button type="button" className="btn btn-p" data-act="allow-once" onClick={() => decide('allowOnce')}>
          Allow once
          <kbd>{chord('↵')}</kbd>
        </button>
      )}
      {offers('allowSession') && (
        <button type="button" className="btn btn-s" data-act="allow-session" onClick={() => decide('allowSession')}>
          Always in this session
        </button>
      )}
      {offers('deny') && (
        <button type="button" className="btn btn-q far" data-act="deny" onClick={() => decide('deny')}>
          Deny
        </button>
      )}
    </div>
  );
}

/** One press answers. Other words go in the composer below. */
function Choices({ conversationId, request }: Of<'question'>) {
  const store = useCoreStore();
  if (!request.choices.length) return null;
  return (
    <div className="req-sheet req-list">
      {request.choices.map((choice, index) => (
        <button
          type="button"
          className="req-row"
          key={choice}
          data-act={`choice-${index + 1}`}
          onClick={() =>
            void store.send({
              method: 'answerQuestion',
              params: { conversationId, requestId: request.id, answer: choice },
            })
          }
        >
          <span className="req-words">{choice}</span>
          <ChevronRight size={15} />
        </button>
      ))}
    </div>
  );
}

/** A press picks or drops a choice, and Send answers with all that are picked. */
function ManyChoices({ request, picked, onPick }: {
  request: Of<'question'>['request'];
  picked: readonly string[];
  onPick(choice: string): void;
}) {
  return (
    <div className="req-sheet req-list">
      {request.choices.map((choice, index) => (
        <button
          type="button"
          role="checkbox"
          aria-checked={picked.includes(choice)}
          className="req-row"
          key={choice}
          data-act={`choice-${index + 1}`}
          onClick={() => onPick(choice)}
        >
          <span className="req-box">
            <Check size={12} strokeWidth={3} />
          </span>
          <span className="req-words">{choice}</span>
        </button>
      ))}
    </div>
  );
}

interface CardProps {
  conversationId: string;
  request: Request;
  /** He holds it folded to its title. */
  folded: boolean;
  /** It came while the chat was open: it is said as it comes. */
  news: boolean;
}

function Card({ conversationId, request, folded, news }: CardProps) {
  const store = useCoreStore();
  const waited = useNow((now) => since(request.sinceMs, now));
  const [picked, setPicked] = useState<readonly string[]>([]);
  const toggle = (choice: string) =>
    setPicked((now) => (now.includes(choice) ? now.filter((c) => c !== choice) : [...now, choice]));

  const toggleFold = () =>
    void store.send({
      method: 'foldRequest',
      params: { conversationId, requestId: request.id, folded: !folded },
    });

  /** What it says, and what answers it. */
  let text: ReactNode = null;
  let answer: ReactNode = null;
  let step = '';
  switch (request.type) {
    case 'approval':
      text = (
        <div className="req-sheet">
          <pre className="req-cmd">{request.command}</pre>
          {request.reason && <p className="req-why">{request.reason}</p>}
        </div>
      );
      answer = <Actions conversationId={conversationId} request={request} />;
      break;
    case 'question':
      if (request.step) step = `${request.step.number} of ${request.step.count} · `;
      if (!request.multiSelect) {
        text = <Choices conversationId={conversationId} request={request} />;
        break;
      }
      text = <ManyChoices request={request} picked={picked} onPick={toggle} />;
      answer = (
        <div className="req-act">
          <button
            type="button"
            className="btn btn-p"
            disabled={!picked.length}
            onClick={() => {
              // In the order of the card, not of his presses.
              const choices = request.choices.filter((choice) => picked.includes(choice));
              void store.send({
                method: 'answerChoices',
                params: { conversationId, requestId: request.id, choices },
              });
            }}
          >
            Send
          </button>
        </div>
      );
      break;
    case 'secret':
      text = (request.detail || request.prompt) && (
        <div className="req-sheet">
          {request.detail && <pre className="req-cmd">{request.detail}</pre>}
          {request.prompt && <p className="req-why">{request.prompt}</p>}
        </div>
      );
      answer = <SecretFields conversationId={conversationId} request={request} />;
      break;
    case 'login':
      text = (
        <div className="req-sheet">
          <pre className="req-cmd">{request.site}</pre>
        </div>
      );
      answer = <LoginFields conversationId={conversationId} request={request} />;
      break;
    case 'unsupported':
      text = (
        <div className="req-sheet">
          <p className="req-why">Ortzi cannot show this request. Answer it in the official app.</p>
        </div>
      );
  }

  return (
    <div
      className="req"
      data-folded={folded || undefined}
      role="group"
      aria-label={`${NAME[request.type]} waiting for you`}
    >
      {/* The whole row takes the press. The button in the title is its way for the keyboard. */}
      <div
        className="req-h"
        onClick={toggleFold}
        // The cursor stays where it is. The title keeps its own press, for its scroll bar.
        onMouseDown={(e) => {
          if (!(e.target instanceof HTMLHeadingElement)) e.preventDefault();
        }}
      >
        {/* The title alone: the time that the card has waited changes, and is not to be said. */}
        <div className="req-t" role={news ? 'alert' : undefined}>
          <h2>
            <button type="button" aria-expanded={!folded}>
              {request.title}
            </button>
          </h2>
        </div>
        <span className="req-w">
          {step}Waiting {waited}
        </span>
        <Mark mark="needsYou" />
        <ChevronDown size={16} aria-hidden />
      </div>
      {/* Hidden and not removed: his ticks and his words stay. `inert`: no key and no focus. */}
      <div className="req-fold" inert={folded}>
        <div className="req-body">
          {text}
          {answer}
        </div>
      </div>
    </div>
  );
}

export function RequestCard({ conversationId }: { conversationId: string }) {
  const request = useCore((s) => s.conversation!.request);
  const folded = useCore((s) => s.conversation!.requestFolded);
  /** What waited when the chat opened is not news. */
  const [opened] = useState(request?.id);
  if (!request) return null;
  return (
    <Card
      key={request.id}
      conversationId={conversationId}
      request={request}
      folded={folded}
      news={request.id !== opened}
    />
  );
}
