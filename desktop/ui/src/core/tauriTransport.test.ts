import { describe, expect, it, vi } from 'vitest';
import { tauriTransport } from './tauriTransport';
import { CoreError } from './transport';
import type { Push, Roster } from './types';

const tauri = vi.hoisted(() => ({
  invoke: vi.fn(),
  /** Delivers an event to the window, once it listens. */
  emit: (() => {}) as (payload: unknown) => void,
  unlisten: vi.fn(),
}));

vi.mock('@tauri-apps/api/core', () => ({ invoke: tauri.invoke }));
vi.mock('@tauri-apps/api/event', () => ({
  listen: async (_name: string, handler: (event: { payload: unknown }) => void) => {
    tauri.emit = (payload) => handler({ payload });
    return tauri.unlisten;
  },
}));

const roster: Roster = { revision: 3, needsYou: [], bots: [] };

function started() {
  const heard: string[] = [];
  const pushes: Push[] = [];
  const transport = tauriTransport();
  transport.start({
    push: (push) => {
      heard.push(push.event);
      pushes.push(push);
    },
    connected: () => heard.push('connected'),
    disconnected: () => heard.push('disconnected'),
  });
  return { transport, heard, pushes };
}

describe('the transport inside the app', () => {
  it('is connected once it listens, and asks for the roster that no push would bring', async () => {
    tauri.invoke.mockResolvedValue(roster);
    const { heard, pushes } = started();
    await vi.waitFor(() => expect(heard).toEqual(['connected', 'roster']));
    expect(pushes).toEqual([{ event: 'roster', payload: roster }]);
    expect(tauri.invoke).toHaveBeenCalledWith('core_call', {
      call: { method: 'roster', params: {} },
    });
  });

  it('hands on the pushes of the core', async () => {
    tauri.invoke.mockResolvedValue(roster);
    const { heard, pushes } = started();
    await vi.waitFor(() => expect(heard).toContain('roster'));
    const push: Push = { event: 'roster', payload: { ...roster, revision: 4 } };
    tauri.emit(push);
    expect(pushes.at(-1)).toEqual(push);
  });

  it('takes its listener away when it stops, so that a reload leaves none behind', async () => {
    tauri.invoke.mockResolvedValue(roster);
    const { transport } = started();
    await transport.stop();
    expect(tauri.unlisten).toHaveBeenCalledOnce();
  });

  it('sends a voice note where waiting for the gateway does not hold the window', async () => {
    tauri.invoke.mockResolvedValue(null);
    const { transport } = started();
    const voice = { audioBase64: 'c291bmQ=', mimeType: 'audio/mp4', seconds: 7 };
    const call = { method: 'send', params: { conversationId: 'c', text: '', voice } } as const;
    await transport.call(call);
    expect(tauri.invoke).toHaveBeenCalledWith('core_voice_call', { call });
  });

  it('rejects a refused call with the reason', async () => {
    const { transport } = started();
    tauri.invoke.mockRejectedValueOnce({ type: 'refused', reason: 'Not built yet' });
    const call = transport.call({ method: 'stop', params: { conversationId: 'c' } });
    await expect(call).rejects.toEqual(new CoreError('Not built yet'));
  });
});
