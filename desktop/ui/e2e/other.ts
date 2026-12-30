// Another client of a rig gateway, as its terminal app is one: it takes a whole set of questions in
// one request. Ortzi, which looks on, shows them one after another.

/** Sends `text` into a session as that client, and lets go of it. */
export async function sendAsAnother(session: string, profile: string, text: string) {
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
  await call('prompt.submit', {
    profile,
    session_id: live.session_id,
    text,
    submission_id: crypto.randomUUID().replaceAll('-', ''),
    clarify_batch: true,
  });
  return () => socket.close();
}
