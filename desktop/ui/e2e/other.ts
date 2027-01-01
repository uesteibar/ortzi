// Another client of a rig gateway, as its terminal app is one: it takes a whole set of questions in
// one request. Ortzi, which looks on, shows them one after another.

/** That client, with a session attached, and how it sends into it. */
async function another(session: string, profile: string) {
  const { ORTZI_GATEWAY: url, ORTZI_TOKEN: token } = process.env;
  const socket = new WebSocket(`${url!.replace(/^http/, 'ws')}/api/ws?token=${token}`);
  await new Promise((done, fail) => {
    socket.onopen = done;
    socket.onerror = () => fail(new Error('The gateway did not take another client'));
  });
  let last = 0;
  const call = (method: string, params: object) =>
    new Promise<Record<string, unknown>>((done, fail) => {
      const id = `other-${++last}`;
      const hear = ({ data }: MessageEvent) => {
        const frame = JSON.parse(String(data));
        if (frame.id !== id) return;
        socket.removeEventListener('message', hear);
        if (frame.error) fail(new Error(`${method}: ${frame.error.message}`));
        else done(frame.result);
      };
      socket.addEventListener('message', hear);
      socket.send(JSON.stringify({ jsonrpc: '2.0', id, method, params }));
    });
  await call('client.hello', { capabilities: { server_requests: true } });
  const live = await call('session.resume', { profile, session_id: session, omit_messages: true });
  const send = (text: string, more: object) =>
    call('prompt.submit', {
      profile,
      session_id: live.session_id,
      text,
      submission_id: crypto.randomUUID().replaceAll('-', ''),
      ...more,
    });
  return { send, leave: () => socket.close() };
}

/** Sends `text` into a session as that client. */
export async function sendAsAnother(session: string, profile: string, text: string) {
  const { send, leave } = await another(session, profile);
  await send(text, { clarify_batch: true });
  return leave;
}

/** Puts `held` messages into the queue of a session that has a turn running. */
export async function fillQueue(session: string, profile: string, held: number) {
  const { send, leave } = await another(session, profile);
  for (let n = 0; n < held; n++) await send(`[[say Held ${n}.]]`, { queued: true });
  leave();
}
