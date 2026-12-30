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
  /** Voice notes are held from now on, until `refuse` or `release` answers them. */
  hold: boolean;
  refuse(): Promise<void>;
  release(): Promise<void>;
}

const test = base.extend<{ wire: Wire }>({
  wire: async ({}, use) => {
    await use({ notes: [], hold: false, refuse: async () => {}, release: async () => {} });
  },
  page: async ({ page, core, wire }, use) => {
    const held: { refuse(): void; release(): void }[] = [];
    const answer = async (how: 'refuse' | 'release') => {
      await expect.poll(() => held.length).toBeGreaterThan(0);
      wire.hold = false;
      held.splice(0).forEach((call) => call[how]());
    };
    wire.refuse = () => answer('refuse');
    wire.release = () => answer('release');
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
        held.push({
          refuse: () => socket.send(JSON.stringify({ id: call.id, error })),
          release: () => server.send(message),
        });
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
const tryAgain = (app: Page) => main(app).getByRole('button', { name: 'Try again' });
const drop = (app: Page) => main(app).getByRole('button', { name: 'Discard', exact: true });
const opacity = (app: Page) => bubble(app).evaluate((node) => getComputedStyle(node).opacity);
const microphoneStates = (app: Page) =>
  app.evaluate(() => (window as unknown as FakeWindow).tracks.map((track) => track.readyState));

async function sendNote(app: Page) {
  await mic(app).click();
  await expect(timer(app)).toHaveText('0:01');
  await send(app).click();
}

/** Every number of voice bubbles that the conversation has had from now on. */
async function countBubbles(app: Page) {
  await app.evaluate(() => {
    const counts = new Set<number>();
    const count = () =>
      counts.add(document.querySelectorAll('main [aria-label^="Voice note, "]').length);
    new MutationObserver(count).observe(document.querySelector('main')!, {
      childList: true,
      subtree: true,
    });
    count();
    Object.assign(window, { counts });
  });
  return () => app.evaluate(() => [...(window as unknown as { counts: Set<number> }).counts]);
}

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

test('send gives the composer back at once, and the row waits for the message', async ({
  app,
  wire,
}) => {
  await openIdle(app);
  wire.hold = true;
  await sendNote(app);

  await expect(recording(app)).toHaveCount(0);
  await expect(field(app)).toHaveValue('');
  await expect(field(app)).toBeFocused();
  await expect(mic(app)).toBeEnabled();
  await expect(bubble(app)).toContainText('Transcribing…');
  await expect(bubble(app)).toContainText('0:01');
  await expect(bubble(app).locator('.vbars')).toHaveCount(1);
  expect(Number(await opacity(app))).toBeLessThan(1);

  const counts = await countBubbles(app);
  await wire.release();
  await expect(bubble(app)).toContainText(TRANSCRIPT);
  await expect(bubble(app)).not.toContainText('Transcribing…');
  await expect.poll(() => opacity(app)).toBe('1');
  // The message took the row's place: never none, never both.
  expect(await counts()).toEqual([1]);
});

test('a refused note says why, and can be sent again', async ({ app, wire }) => {
  await openIdle(app);
  wire.hold = true;
  await sendNote(app);
  await wire.refuse();

  await expect(main(app)).toContainText(REASON);
  await expect(toast(app)).toHaveCount(0);
  await expect(bubble(app)).not.toContainText('Transcribing…');
  await expect.poll(() => opacity(app)).toBe('1');
  await expect(tryAgain(app)).toBeVisible();
  await expect(drop(app)).toBeVisible();

  await tryAgain(app).click();
  await expect(bubble(app)).toContainText(TRANSCRIPT);
  await expect(bubble(app)).toHaveCount(1);
  await expect(main(app)).not.toContainText(REASON);
  expect(wire.notes[1]).toEqual(wire.notes[0]);
});

test('a refused note can be discarded', async ({ app, wire }) => {
  await openIdle(app);
  wire.hold = true;
  await sendNote(app);
  await wire.refuse();
  await drop(app).click();

  await expect(bubble(app)).toHaveCount(0);
  await expect(main(app)).not.toContainText(REASON);
  expect(wire.notes).toHaveLength(1);
});

test('while a note is on its way he writes, and records another', async ({ app, wire }) => {
  await openIdle(app);
  wire.hold = true;
  await sendNote(app);
  await field(app).fill(TYPED);
  await field(app).press('Enter');
  await expect(main(app).locator('.bubble', { hasText: TYPED })).toBeVisible();

  await sendNote(app);
  await expect(bubble(app).filter({ hasText: 'Transcribing…' })).toHaveCount(2);
  await wire.release();
  await expect(bubble(app).filter({ hasText: TRANSCRIPT })).toHaveCount(2);
  await expect(bubble(app)).toHaveCount(2);
});

test('a note that is pending or refused is there when he comes back', async ({ app, wire }) => {
  await openIdle(app);
  wire.hold = true;
  await sendNote(app);
  await botRow(app, 'Civic').click();
  await expect(bubble(app)).toHaveCount(0);
  await openIdle(app);
  await expect(bubble(app)).toContainText('Transcribing…');

  await botRow(app, 'Civic').click();
  await expect(bubble(app)).toHaveCount(0);
  await wire.refuse();
  await openIdle(app);
  await expect(main(app)).toContainText(REASON);
  await expect(tryAgain(app)).toBeVisible();
});

async function newSession(app: Page) {
  await botRow(app, 'Civic').click();
  await app.getByRole('button', { name: 'New session', exact: true }).click();
  await expect(main(app).getByRole('heading', { level: 1 })).toHaveText('New session');
}

const title = (app: Page) => main(app).getByRole('heading', { level: 1 });

test('a voice note starts a new session', async ({ app, wire }) => {
  await newSession(app);
  wire.hold = true;
  await mic(app).click();
  await expect(recording(app)).toContainText('Recording');
  // Esc leaves only an empty draft, and this one holds a note.
  await app.keyboard.press('Escape');
  await send(app).click();

  await expect(bubble(app)).toContainText('Transcribing…');
  await app.keyboard.press('Escape');
  await expect(title(app)).toHaveText('New session');

  // The session is not there yet: what he writes waits for it.
  await field(app).fill(TYPED);
  await field(app).press('Enter');
  await expect(main(app).getByRole('button', { name: 'Send', exact: true })).toBeDisabled();
  await expect(field(app)).toHaveValue(TYPED);

  await wire.release();
  await expect(title(app)).not.toHaveText('New session');
  await expect(bubble(app)).toContainText(TRANSCRIPT);
  await expect(bubble(app)).toHaveCount(1);
  await expect(field(app)).toHaveValue(TYPED);
  expect(wire.notes.map((note) => note.method)).toEqual(['createSession']);
});

test('a second note recorded in the draft goes with it into the session', async ({
  app,
  wire,
}) => {
  await newSession(app);
  wire.hold = true;
  await sendNote(app);
  await mic(app).click();
  await expect(send(app)).toBeDisabled();

  await wire.release();
  await expect(title(app)).not.toHaveText('New session');
  await expect(recording(app)).toContainText('Recording');
  await send(app).click();
  await expect(bubble(app).filter({ hasText: TRANSCRIPT })).toHaveCount(2);
  expect(wire.notes.map((note) => note.method)).toEqual(['createSession', 'send']);
});

test('a refused first note stays in the draft, and can start the session', async ({
  app,
  wire,
}) => {
  await newSession(app);
  wire.hold = true;
  await sendNote(app);
  await wire.refuse();
  await expect(main(app)).toContainText(REASON);

  await botRow(app, 'Orbit').click();
  await newSession(app);
  await tryAgain(app).click();
  await expect(title(app)).not.toHaveText('New session');
  await expect(bubble(app)).toContainText(TRANSCRIPT);
  expect(wire.notes.map((note) => note.method)).toEqual(['createSession', 'createSession']);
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

test('Esc during a recording stops no turn, and keeps the recording', async ({ app }) => {
  await app.locator('.srow[data-session]', { hasText: 'MER-378' }).click();
  await mic(app).click();
  await expect(recording(app)).toBeVisible();
  await app.keyboard.press('Escape');
  await app.waitForTimeout(300);
  await expect(recording(app)).toBeVisible();
  await discard(app).click();
  await expect(field(app)).toHaveAttribute('placeholder', 'Steer Orbit while it works');
});
