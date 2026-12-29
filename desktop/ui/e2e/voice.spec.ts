// A voice note, from the mic button to the bubble. The microphone is a tone and the recorder is a
// fake; the test stands between the page and the core to read the note and to refuse it.
import type { Page } from '@playwright/test';
import type { VoiceNote } from '../src/core/types';
import { botRow, expect, test as base } from './harness';

const MIME = 'audio/fake';
const SOUND = 'sound';
const TRANSCRIPT = 'This is a sample voice note from the fixture backend.';
const REASON = 'The note has no words';
const TYPED = 'half a thought';

interface FakeWindow extends Window {
  refuseMicrophone?: boolean;
  tracks: MediaStreamTrack[];
}

function fakeMicrophone([mimeType, sound]: string[]) {
  const scope = window as unknown as FakeWindow;
  scope.tracks = [];
  navigator.mediaDevices.getUserMedia = async () => {
    if (scope.refuseMicrophone) throw new DOMException('refused', 'NotAllowedError');
    const context = new AudioContext();
    const tone = context.createOscillator();
    const out = context.createMediaStreamDestination();
    tone.connect(out);
    tone.start();
    scope.tracks.push(...out.stream.getTracks());
    return out.stream;
  };
  window.MediaRecorder = class {
    state = 'inactive';
    mimeType = mimeType!;
    ondataavailable?: (event: { data: Blob }) => void;
    onstop?: () => void;
    start() {
      this.state = 'recording';
    }
    stop() {
      this.state = 'inactive';
      setTimeout(() => {
        this.ondataavailable?.({ data: new Blob([sound!]) });
        this.onstop?.();
      });
    }
  } as unknown as typeof MediaRecorder;
}

interface Wire {
  /** Every voice note that the page sent, with the method that carried it. */
  notes: { method: string; voice: VoiceNote }[];
  /** Voice notes are held from now on, until `refuse`. */
  hold: boolean;
  refuse(): Promise<void>;
}

const test = base.extend<{ wire: Wire }>({
  wire: async ({}, use) => {
    await use({ notes: [], hold: false, refuse: async () => {} });
  },
  page: async ({ page, core, wire }, use) => {
    const held: (() => void)[] = [];
    wire.refuse = async () => {
      await expect.poll(() => held.length).toBeGreaterThan(0);
      wire.hold = false;
      held.splice(0).forEach((answer) => answer());
    };
    await page.addInitScript(fakeMicrophone, [MIME, SOUND]);
    await page.routeWebSocket(core, (socket) => {
      const server = socket.connectToServer();
      socket.onMessage((message) => {
        const call = JSON.parse(String(message)) as {
          id: number;
          method: string;
          params: { voice?: VoiceNote };
        };
        const { voice } = call.params;
        if (voice) wire.notes.push({ method: call.method, voice });
        if (!voice || !wire.hold) return server.send(message);
        const error = { type: 'refused', reason: REASON };
        held.push(() => socket.send(JSON.stringify({ id: call.id, error })));
      });
    });
    await use(page);
  },
});

const main = (app: Page) => app.getByRole('main');
const field = (app: Page) => main(app).getByRole('textbox', { name: 'Message' });
const mic = (app: Page) => main(app).getByRole('button', { name: 'Record a voice note' });
const recording = (app: Page) => main(app).getByRole('group', { name: 'Voice note', exact: true });
const timer = (app: Page) => recording(app).getByRole('timer');
const discard = (app: Page) => app.getByRole('button', { name: 'Discard the voice note' });
const send = (app: Page) => app.getByRole('button', { name: 'Send the voice note' });
const bubble = (app: Page) => main(app).getByRole('group', { name: /^Voice note, \d+:\d\d$/ });
const toast = (app: Page) => app.locator('.toast');
const sessions = (app: Page) => app.getByRole('complementary', { name: 'Sessions' });
const microphoneStates = (app: Page) =>
  app.evaluate(() => (window as unknown as FakeWindow).tracks.map((track) => track.readyState));

async function openIdle(app: Page) {
  await botRow(app, 'Orbit').click();
  await sessions(app).getByRole('button', { name: /MER-366/ }).click();
  await expect(main(app).getByRole('heading', { level: 1 })).toContainText('MER-366');
}

test('recording shows the time and the sound, and discard brings the typed text back', async ({
  app,
}) => {
  await openIdle(app);
  await field(app).fill(TYPED);
  await mic(app).click();

  await expect(recording(app)).toContainText('Recording');
  await expect(field(app)).toHaveCount(0);
  await expect(timer(app)).toHaveText('0:00');
  await expect(timer(app)).toHaveText('0:02');
  // The newest bar has the height of the tone, far above that of silence.
  const newest = recording(app).locator('.wave i').last();
  await expect
    .poll(() => newest.evaluate((bar) => new DOMMatrix(getComputedStyle(bar).transform).d))
    .toBeGreaterThan(0.5);

  await discard(app).click();
  await expect(field(app)).toHaveValue(TYPED);
  await expect(field(app)).toBeFocused();
  await expect.poll(() => microphoneStates(app)).toEqual(['ended']);
});

test('send hands the note to the core and shows it as a voice note', async ({ app, wire }) => {
  await openIdle(app);
  await field(app).fill(TYPED);
  await mic(app).click();
  await expect(timer(app)).toHaveText('0:01');
  await expect(send(app)).toBeFocused();
  await app.keyboard.press('Enter');

  await expect(bubble(app)).toContainText(TRANSCRIPT);
  await expect(bubble(app)).toContainText('0:01');
  // No audio is kept, so nothing in the bubble looks like it plays.
  await expect(bubble(app).locator('svg.lucide-mic')).toHaveCount(1);
  await expect(bubble(app).locator('svg.lucide-play')).toHaveCount(0);
  await expect(recording(app)).toHaveCount(0);
  await expect(field(app)).toHaveValue(TYPED);
  expect(wire.notes).toEqual([
    {
      method: 'send',
      voice: { audioBase64: btoa(SOUND), mimeType: MIME, seconds: 1 },
    },
  ]);
  expect(await microphoneStates(app)).toEqual(['ended']);
});

test('a voice note starts a new session', async ({ app, wire }) => {
  await botRow(app, 'Civic').click();
  await app.getByRole('button', { name: 'New session', exact: true }).click();
  await mic(app).click();
  await expect(recording(app)).toContainText('Recording');
  // Esc leaves only an empty draft, and this one holds a note.
  await app.keyboard.press('Escape');
  await send(app).click();

  await expect(bubble(app)).toContainText(TRANSCRIPT);
  await expect(main(app).getByRole('heading', { level: 1 })).not.toHaveText('New session');
  expect(wire.notes.map((note) => note.method)).toEqual(['createSession']);
});

test('while the core works the note stays, and a refusal keeps it', async ({ app, wire }) => {
  await openIdle(app);
  wire.hold = true;
  await mic(app).click();
  await expect(timer(app)).toHaveText('0:01');
  await send(app).click();

  await expect(recording(app)).toContainText('Sending');
  await expect(send(app)).toHaveAttribute('aria-busy', 'true');
  await expect(discard(app)).toBeDisabled();

  await wire.refuse();
  await expect(toast(app)).toContainText(REASON);
  await expect(recording(app)).toContainText('Recorded');
  await expect(timer(app)).toHaveText('0:01');

  await send(app).click();
  await expect(bubble(app)).toContainText(TRANSCRIPT);
  expect(wire.notes[1]).toEqual(wire.notes[0]);
});

test('leaving the conversation stops the recording and keeps it', async ({ app }) => {
  await openIdle(app);
  await mic(app).click();
  await expect(timer(app)).toHaveText('0:01');

  await botRow(app, 'Civic').click();
  await expect(recording(app)).toHaveCount(0);
  await expect.poll(() => microphoneStates(app)).toEqual(['ended']);

  await openIdle(app);
  await expect(recording(app)).toContainText('Recorded');
});

test('a refused microphone is said, and the composer stays', async ({ app }) => {
  await openIdle(app);
  await field(app).fill(TYPED);
  await app.evaluate(() => void ((window as unknown as FakeWindow).refuseMicrophone = true));
  await mic(app).click();

  await expect(toast(app)).toContainText('Ortzi cannot use the microphone');
  await expect(recording(app)).toHaveCount(0);
  await expect(field(app)).toHaveValue(TYPED);
  await expect(field(app)).toBeFocused();
});
