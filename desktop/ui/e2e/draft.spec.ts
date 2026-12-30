import type { Page } from '@playwright/test';
import { botRow, expect, test } from './harness';

const title = (app: Page) => app.getByRole('main').getByRole('heading', { level: 1 });
const sentence = (app: Page) => app.getByRole('main').locator('.say');
const field = (app: Page) => app.getByRole('textbox', { name: 'Message' });
const sessions = (app: Page) => app.getByRole('complementary', { name: 'Sessions' });

/** The draft of one place is on screen, with the cursor in it. */
async function drafting(app: Page, place: string) {
  const [bot, project = 'no project'] = place.split(' › ');
  await expect(title(app)).toHaveText('New session');
  await expect(sentence(app)).toHaveText(`Start a session with ${bot} in ${project}.`);
  await expect(app.getByText('The session starts with your first message.')).toBeVisible();
  await expect(field(app)).toBeFocused();
}

async function leave(app: Page, back: string) {
  await app.keyboard.press('Escape');
  await expect(title(app)).toHaveText(back);
}

test('each way into a draft names its place', async ({ app }) => {
  await botRow(app, 'Orbit').click();
  await expect(title(app)).toHaveText('Orbit');

  // The "+" of the column, above the one of the sessions without a project.
  const header = sessions(app)
    .getByRole('button', { name: 'New session in Orbit', exact: true })
    .first();
  await expect(header).toHaveAttribute('title', /^New session in Orbit \((⌘|Ctrl )N\)$/);
  await header.click();
  await drafting(app, 'Orbit');
  await leave(app, 'Orbit');

  const onProject = sessions(app).getByRole('button', { name: 'New session in Orbit › Meridian' });
  await expect(onProject).toHaveAttribute('title', 'New session in Orbit › Meridian');
  await sessions(app).getByRole('region', { name: 'Meridian' }).locator('.gh').hover();
  await onProject.click();
  await drafting(app, 'Orbit › Meridian');
  await leave(app, 'Orbit');

  await sessions(app).getByRole('button', { name: /MER-377/ }).click();
  await expect(title(app)).toContainText('MER-377');
  await app.keyboard.press('Alt+n');
  await drafting(app, 'Orbit › Meridian');
  await app.keyboard.press('Escape');
  await expect(title(app)).toContainText('MER-377');
  await app.keyboard.press('Control+n');
  await drafting(app, 'Orbit › Meridian');
  await app.keyboard.press('Escape');

  await app.keyboard.press('Control+k');
  await app.keyboard.type('meridian');
  await app.getByRole('option', { name: 'New session in Orbit › Meridian' }).click();
  await drafting(app, 'Orbit › Meridian');

  await botRow(app, 'Civic').click();
  await app.getByRole('button', { name: 'New session', exact: true }).click();
  await drafting(app, 'Civic');
  await leave(app, 'Civic');

  const picker = app.getByRole('dialog', { name: 'New session: pick a place' });
  for (const open of [
    () => app.getByRole('button', { name: 'New session in a place you pick' }).click(),
    () => app.keyboard.press('Alt+Shift+N'),
    () => app.keyboard.press('Control+Shift+N'),
  ]) {
    await open();
    await expect(picker).toBeVisible();
    await app.keyboard.press('Escape');
    await expect(picker).toBeHidden();
  }
});

test('the first message creates the session, and no key brings the empty draft back', async ({
  app,
}) => {
  await botRow(app, 'Orbit').click();
  const meridian = sessions(app).getByRole('region', { name: 'Meridian' });
  const count = Number(await meridian.locator('.gcount').innerText());
  // A collapsed project opens for its new session.
  await meridian.locator('.gh').click();
  await meridian.locator('.gh').hover();
  await sessions(app).getByRole('button', { name: 'New session in Orbit › Meridian' }).click();
  await drafting(app, 'Orbit › Meridian');

  await app.keyboard.type('Check the saved views');
  await app.keyboard.press('Enter');

  await expect(title(app)).toHaveText('Check the saved views');
  await expect(app.getByRole('main').locator('.bubble')).toHaveText('Check the saved views');
  await expect(meridian.locator('.gcount')).toHaveText(String(count + 1));
  const first = meridian.locator('.srow').first();
  await expect(first).toContainText('Check the saved views');
  await expect(first).toHaveAttribute('data-mark', 'work');
  await expect(first).toHaveAttribute('aria-current', 'page');

  await app.keyboard.press('Escape');
  await app.keyboard.press('Escape');
  await expect(title(app)).toHaveText('Check the saved views');
});

test('typed text stays for its place, and Esc leaves only an empty draft', async ({ app }) => {
  await botRow(app, 'Orbit').click();
  await expect(title(app)).toHaveText('Orbit');
  await app.keyboard.press('Alt+n');
  await drafting(app, 'Orbit');
  await app.keyboard.type('half a thought');
  await app.keyboard.press('Escape');
  await expect(title(app)).toHaveText('New session');

  await botRow(app, 'Juno').click();
  await expect(title(app)).toHaveText('Juno');
  await botRow(app, 'Orbit').click();
  await expect(title(app)).toHaveText('Orbit');
  await app.keyboard.press('Alt+n');
  await expect(field(app)).toHaveValue('half a thought');

  await field(app).fill('');
  await leave(app, 'Orbit');
});

test('a first session makes the sessions column come in', async ({ app }) => {
  await botRow(app, 'Civic').click();
  await expect(title(app)).toHaveText('Civic');
  await expect(sessions(app)).toHaveAttribute('inert', '');

  await app.getByRole('button', { name: 'New session', exact: true }).click();
  await drafting(app, 'Civic');
  await app.keyboard.type('Plan the week');
  await app.keyboard.press('Enter');

  await expect(title(app)).toHaveText('Plan the week');
  await expect(sessions(app)).not.toHaveAttribute('inert', '');
  await expect(sessions(app).getByRole('heading', { name: 'Civic' })).toBeVisible();
  await expect(sessions(app).getByRole('button', { name: /Plan the week/ })).toBeVisible();
});

const REASON = 'The gateway did not create the session';

const send = (page: Page) => page.getByRole('main').getByRole('button', { name: 'Send', exact: true });
const working = (page: Page) => page.getByRole('main').locator('.send .mk-work');
const newSession = (page: Page) => page.getByRole('button', { name: 'New session', exact: true });

/** A draft of Civic whose core makes no session until the test says how that ends. */
async function slowSession(page: Page, site: string, core: string) {
  const wire = { asked: 0, release: () => {}, refuse: () => {} };
  await page.routeWebSocket(core, (socket) => {
    const server = socket.connectToServer();
    socket.onMessage((message) => {
      const { id, method } = JSON.parse(String(message)) as { id: number; method: string };
      if (method !== 'createSession') return server.send(message);
      const error = { type: 'refused', reason: REASON };
      wire.asked++;
      wire.release = () => server.send(message);
      wire.refuse = () => socket.send(JSON.stringify({ id, error }));
    });
  });
  await page.goto(`${site}/?bridge=${encodeURIComponent(core)}`);
  await botRow(page, 'Civic').click();
  await newSession(page).click();
  await drafting(page, 'Civic');
  await field(page).fill('Plan the week');
  await page.keyboard.press('Enter');
  await expect.poll(() => wire.asked).toBe(1);
  return wire;
}

test('while its session is being made, a draft says so and stays usable', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  const wire = await slowSession(page, site, core);
  await expect(field(page)).toHaveValue('');
  await expect(send(page)).toHaveAttribute('aria-busy', 'true');
  await expect(working(page)).toBeVisible();

  // The field takes what he types next, and Enter makes no second session.
  await field(page).fill('And one more thing');
  await page.keyboard.press('Enter');
  await expect(send(page)).toBeDisabled();
  await expect(field(page)).toHaveValue('And one more thing');

  await botRow(page, 'Orbit').click();
  await expect(title(page)).toHaveText('Orbit');
  await expect(working(page)).toHaveCount(0);
  await botRow(page, 'Civic').click();
  await newSession(page).click();
  await expect(working(page)).toBeVisible();
  await expect(field(page)).toHaveValue('And one more thing');
  expect(wire.asked).toBe(1);

  wire.release();
  await expect(title(page)).toHaveText('Plan the week');
  await expect(field(page)).toHaveValue('And one more thing');
  await expect(working(page)).toHaveCount(0);
});

test('a refused first message comes back, also after he left the draft and returned', async ({
  page,
  site,
  core,
  problems,
}) => {
  void problems;
  const wire = await slowSession(page, site, core);
  await leave(page, 'Civic');
  await newSession(page).click();
  await drafting(page, 'Civic');
  await field(page).fill('Soon');

  wire.refuse();
  await expect(field(page)).toHaveValue('Plan the week\nSoon');
  await expect(working(page)).toHaveCount(0);
  await expect(send(page)).toBeEnabled();
});
