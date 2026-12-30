// What waits for him, docked above the composer so that it cannot scroll away.
import type { ApprovalDecision, Request } from '../../core/types';
import { useCore, useCoreStore } from '../core';
import { since } from '../format';
import { chord } from '../keys';
import { Mark } from '../Mark';
import { useNow } from '../useNow';

function Card({ conversationId, request }: { conversationId: string; request: Request }) {
  const store = useCoreStore();
  const waited = useNow((now) => since(request.sinceMs, now));
  const requestId = request.id;
  const approval = request.type === 'approval';

  const decide = (decision: ApprovalDecision) =>
    void store.send({
      method: 'answerApproval',
      params: { conversationId, requestId, decision },
    });

  return (
    <div
      className="req"
      role="group"
      aria-label={`${approval ? 'Approval' : 'Question'} waiting for you`}
    >
      <div className="req-h">
        <Mark mark="needsYou" />
        <h2>{request.title}</h2>
        <span className="req-w">Waiting {waited}</span>
      </div>
      {request.type === 'approval' ? (
        <>
          <pre className="req-cmd">{request.command}</pre>
          <p className="req-why">{request.reason}</p>
          <div className="req-act">
            <button type="button" className="btn btn-q" data-act="deny" onClick={() => decide('deny')}>
              Deny
            </button>
            <span className="grow" />
            <button type="button" className="btn btn-s" data-act="allow-session" onClick={() => decide('allowSession')}>
              Always in this session
            </button>
            <button type="button" className="btn btn-p" data-act="allow-once" onClick={() => decide('allowOnce')}>
              Allow once
              <kbd>{chord('↵')}</kbd>
            </button>
          </div>
        </>
      ) : (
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
                  params: { conversationId, requestId, answer: choice },
                })
              }
            >
              {choice}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

export function RequestCard({ conversationId }: { conversationId: string }) {
  const request = useCore((s) => s.conversation!.request);
  if (!request) return null;
  return <Card key={request.id} conversationId={conversationId} request={request} />;
}
