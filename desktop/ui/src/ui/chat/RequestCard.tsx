// What waits for him, docked above the composer so that it cannot scroll away. The text of a tall
// card scrolls, and what answers it stays in sight.
import { Check } from 'lucide-react';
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
      {offers('deny') && (
        <button type="button" className="btn btn-q" data-act="deny" onClick={() => decide('deny')}>
          Deny
        </button>
      )}
      <span className="grow" />
      {offers('allowSession') && (
        <button type="button" className="btn btn-s" data-act="allow-session" onClick={() => decide('allowSession')}>
          Always in this session
        </button>
      )}
      {offers('allowOnce') && (
        <button type="button" className="btn btn-p" data-act="allow-once" onClick={() => decide('allowOnce')}>
          Allow once
          <kbd>{chord('↵')}</kbd>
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
    <div className="req-ch">
      {request.choices.map((choice, index) => (
        <button
          type="button"
          className="btn btn-s"
          key={choice}
          data-act={`choice-${index + 1}`}
          onClick={() =>
            void store.send({
              method: 'answerQuestion',
              params: { conversationId, requestId: request.id, answer: choice },
            })
          }
        >
          {choice}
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
    <div className="req-ch req-many">
      {request.choices.map((choice, index) => (
        <button
          type="button"
          role="checkbox"
          aria-checked={picked.includes(choice)}
          className="btn btn-s"
          key={choice}
          data-act={`choice-${index + 1}`}
          onClick={() => onPick(choice)}
        >
          <span className="req-box">
            <Check size={12} strokeWidth={3} />
          </span>
          {choice}
        </button>
      ))}
    </div>
  );
}

function Card({ conversationId, request }: { conversationId: string; request: Request }) {
  const store = useCoreStore();
  const waited = useNow((now) => since(request.sinceMs, now));
  const [picked, setPicked] = useState<readonly string[]>([]);
  const toggle = (choice: string) =>
    setPicked((now) => (now.includes(choice) ? now.filter((c) => c !== choice) : [...now, choice]));

  /** What it says, and what answers it. */
  let text: ReactNode = null;
  let answer: ReactNode = null;
  let step = '';
  switch (request.type) {
    case 'approval':
      text = (
        <>
          <pre className="req-cmd">{request.command}</pre>
          <p className="req-why">{request.reason}</p>
        </>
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
        <button
          type="button"
          className="btn btn-p req-go"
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
      );
      break;
    case 'secret':
      text = (
        <>
          {request.detail && <pre className="req-cmd">{request.detail}</pre>}
          {request.prompt && <p className="req-why">{request.prompt}</p>}
        </>
      );
      answer = <SecretFields conversationId={conversationId} request={request} />;
      break;
    case 'login':
      text = <pre className="req-cmd">{request.site}</pre>;
      answer = <LoginFields conversationId={conversationId} request={request} />;
      break;
    case 'unsupported':
      text = <p className="req-why">Ortzi cannot show this request. Answer it in the official app.</p>;
  }

  return (
    <div className="req" role="group" aria-label={`${NAME[request.type]} waiting for you`}>
      <div className="req-b">
        <div className="req-h">
          <Mark mark="needsYou" />
          <h2>{request.title}</h2>
          <span className="req-w">
            {step}Waiting {waited}
          </span>
        </div>
        {text}
      </div>
      {answer}
    </div>
  );
}

export function RequestCard({ conversationId }: { conversationId: string }) {
  const request = useCore((s) => s.conversation!.request);
  if (!request) return null;
  return <Card key={request.id} conversationId={conversationId} request={request} />;
}
