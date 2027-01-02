// A bot's HTML: a widget runs in its reply, locked, and its button asks the bot in a turn with no
// bubble; a page that the bot opened is a card that opens over the window; what wants the internet
// asks first. docs/design.md, "A bot's HTML".
import type { Page } from "@playwright/test";
import { botRow, expect, test as base } from "./harness";
import { main } from "./staged";

/** The frame of a widget says in the console what its policy kept from it: that is no problem. */
const test = base.extend({
  problems: async ({ page }, use) => {
    const problems: string[] = [];
    const kept = /violates the following Content Security Policy/;
    page.on(
      "console",
      (m) =>
        void (
          m.type() === "error" &&
          !kept.test(m.text()) &&
          problems.push(m.text())
        ),
    );
    page.on("pageerror", (e) => void problems.push(e.message));
    await use(problems);
    expect(problems).toEqual([]);
  },
});

async function openShaping(app: Page) {
  await botRow(app, "Orbit").click();
  await app
    .getByRole("complementary", { name: "Sessions" })
    .getByRole("button", { name: /Shaping/ })
    .first()
    .click();
  await expect(main(app).getByRole("heading", { level: 1 })).toContainText(
    "Shaping",
  );
}

const runs = (app: Page) => main(app).frameLocator('iframe[title="runs.html"]');

test.use({ permissions: ["clipboard-read", "clipboard-write"] });

test("a widget runs flush in its reply, with the theme, and follows its height", async ({
  app,
}) => {
  await openShaping(app);
  const frame = main(app).locator('iframe[title="runs.html"]');
  await expect(runs(app).getByText("Runs per day")).toBeVisible();
  await expect(frame).toHaveAttribute("sandbox", "allow-scripts");
  const height = await frame.evaluate(
    (node) => node.getBoundingClientRect().height,
  );
  expect(height).toBeGreaterThanOrEqual(120);
  expect(height).toBeLessThanOrEqual(1200);
  const inside = await runs(app)
    .locator("body")
    .evaluate((body) => ({
      margin: getComputedStyle(body).margin,
      font: getComputedStyle(body).fontFamily,
      foreground: getComputedStyle(document.documentElement).getPropertyValue(
        "--foreground",
      ),
    }));
  expect(inside).toEqual({
    margin: "0px",
    font: expect.stringContaining("Allo"),
    foreground: "#0f0f0f",
  });

  // Copy on a live widget reply takes only the bot's words, never HTML or a path; a page card has none.
  const widgetRow = main(app)
    .locator(".row.bot")
    .filter({ has: app.locator('iframe[title="runs.html"]') });
  await widgetRow.hover();
  await widgetRow.getByRole("button", { name: "Copy message" }).click();
  const copied = await app.evaluate(() => navigator.clipboard.readText());
  expect(copied).toBe(
    "Quieter than it looks: one day does most of the work.\n\nruns.html\n\nI made the dashboard mockup as a page:",
  );
  const pageRow = main(app)
    .locator(".row.bot")
    .filter({ hasText: "Dashboard mockup" });
  await expect(
    pageRow.getByRole("button", { name: "Copy message" }),
  ).toHaveCount(0);
});

test("a press on its button asks the bot with no bubble, and a script alone may not", async ({
  app,
}) => {
  await openShaping(app);
  const ask = runs(app).getByRole("button", { name: "Why was Thursday high?" });
  await expect(ask).toBeVisible();
  const bubbles = main(app).locator(".row.me");
  const before = await bubbles.count();

  // A script that asks by itself gets a refusal, and a quiet line says why.
  const refused = await runs(app)
    .locator("body")
    .evaluate(() =>
      (
        window as unknown as { hermes: { send(t: string): Promise<unknown> } }
      ).hermes.send("hi"),
    );
  expect(refused).toEqual({ ok: false, error: "Press a button in it to ask" });
  const widget = main(app).locator(".wgl", {
    has: app.locator('iframe[title="runs.html"]'),
  });
  await expect(widget.locator('.wgl-l[role="status"]')).toHaveText(
    "Press a button in it to ask",
  );

  await ask.click();
  await expect(
    main(app).getByText(
      "Thursday: 31 runs, 24 of them were retries of one job.",
    ),
  ).toBeVisible();
  await expect(bubbles).toHaveCount(before);
  // The turn changed its file: it shows the new one in place, and the chat stays where it was.
  await expect(
    runs(app).getByText(
      "Thursday: 31 runs, 24 of them were retries of one job.",
    ),
  ).toBeVisible();
});

test("a page is a card that opens over the window, and Esc closes it", async ({
  app,
}) => {
  await openShaping(app);
  const card = main(app).getByRole("button", {
    name: "Open Dashboard mockup, page",
  });
  await expect(card).toContainText("Page");
  await card.click();
  const viewer = app.getByRole("dialog", { name: "Dashboard mockup" });
  await expect(viewer.getByRole("button", { name: "Save" })).toBeVisible();
  await expect(viewer.frameLocator("iframe").locator("body")).toContainText(
    "Runs",
  );
  await app.keyboard.press("Escape");
  await expect(viewer).toBeHidden();
  await expect(card).toBeFocused();
});

test("a widget that wants the internet loads nothing until he allows its host", async ({
  app,
}) => {
  await openShaping(app);
  const line = main(app).locator(".wgl-l", {
    hasText: "Needs cdn.jsdelivr.net",
  });
  await expect(line).toBeVisible();
  const loads: string[] = [];
  app.on("request", (request) => void loads.push(request.url()));
  await line.getByRole("button", { name: "Allow cdn.jsdelivr.net" }).click();
  await expect
    .poll(() =>
      loads.some((url) => url.startsWith("https://cdn.jsdelivr.net/")),
    )
    .toBe(true);
});
