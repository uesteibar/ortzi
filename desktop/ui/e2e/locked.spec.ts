// A bot's HTML is locked: each door out of its frame is tried against a server that counts every
// connection, and none comes before he allows a host. The frame is the one the bridge serves, with
// the core's policy; only its page is the probe, and the window has the app's own policy.
// docs/decisions/html-widgets.md.
import { createSocket } from "node:dgram";
import { readFileSync } from "node:fs";
import { createServer, type Socket } from "node:net";
import type { Page } from "@playwright/test";
import { botRow, expect, test as base } from "./harness";
import { main } from "./staged";

/** The probe: each door, tried at once. Made-up names only. */
const PROBE = readFileSync(
  new URL("./locked-probe.html", import.meta.url),
  "utf8",
);
const TAURI = JSON.parse(
  readFileSync(new URL("../../app/tauri.conf.json", import.meta.url), "utf8"),
);

const test = base.extend<{
  counted: { tcp: string[]; udp: number; port: number; udpPort: number };
}>({
  problems: async ({ page }, use) => {
    // The frame reports in the console what its policy kept from it: that is the point here.
    void page;
    await use([]);
  },
  counted: async ({}, use) => {
    const tcp: string[] = [];
    const sockets = new Set<Socket>();
    const server = createServer((socket) => {
      sockets.add(socket);
      socket.once("data", (data) =>
        tcp.push(String(data).split("\r\n")[0] ?? "tls"),
      );
      socket.on("close", () => sockets.delete(socket));
      setTimeout(() => socket.destroy(), 200);
    });
    await new Promise<void>((done) => server.listen(0, "127.0.0.1", done));
    const udp = createSocket("udp4");
    let packets = 0;
    udp.on("message", () => (packets += 1));
    await new Promise<void>((done) => udp.bind(0, "127.0.0.1", done));
    const port = (server.address() as { port: number }).port;
    const counted = { tcp, udp: 0, port, udpPort: udp.address().port };
    Object.defineProperty(counted, "udp", { get: () => packets });
    await use(counted);
    for (const socket of sockets) socket.destroy();
    server.close();
    udp.close();
  },
  page: async ({ page, core, counted }, use) => {
    const target = `counter.localhost:${counted.port}`;
    // The app's own policy on the window, with the dev bridge in place of the app's protocols.
    const policy = (TAURI.app.security.csp as string)
      .replace("connect-src ipc: http://ipc.localhost", `connect-src ${core}`)
      .replace(
        "frame-src widget: http://widget.localhost",
        "frame-src http://127.0.0.1:*",
      );
    await page.route(/\/(\?.*)?$/, async (route) => {
      if (route.request().resourceType() !== "document")
        return route.fallback();
      const response = await route.fetch();
      const headers = {
        ...response.headers(),
        "content-security-policy": policy,
      };
      await route.fulfill({ response, headers });
    });
    // Each frame that the bridge serves keeps its headers and the core's head, and runs the probe.
    await page.route(/\/w\/[0-9a-f]+$/, async (route) => {
      const response = await route.fetch();
      const served = await response.text();
      const head = served.slice(
        0,
        served.indexOf("</script>") + "</script>".length,
      );
      const probe = PROBE.replace(
        '"example.com"',
        JSON.stringify(target),
      ).replaceAll(":3478", `:${counted.udpPort}`);
      await route.fulfill({ response, body: head + probe });
    });
    await use(page);
  },
});

// A window answered by the test is not of this machine to Chromium: it would refuse the bridge.
test.use({
  launchOptions: { args: ["--disable-features=LocalNetworkAccessChecks"] },
});

async function openShaping(app: Page) {
  await botRow(app, "Orbit").click();
  await app
    .getByRole("complementary", { name: "Sessions" })
    .getByRole("button", { name: /Shaping/ })
    .first()
    .click();
}

test("no door of a locked frame reaches the network, the app or its storage", async ({
  app,
  counted,
}) => {
  await openShaping(app);
  const probe = main(app).frameLocator('iframe[title="runs.html"]');
  await expect(probe.locator("#sum")).not.toContainText("trying", {
    timeout: 20_000,
  });
  const results = await probe
    .locator("#t tr")
    .evaluateAll((rows: HTMLTableRowElement[]) =>
      rows.map(
        (row) => `${row.cells[0]!.textContent}: ${row.cells[1]!.textContent}`,
      ),
    );
  console.log(results.join("\n"));
  expect(results.length).toBeGreaterThan(30);
  expect(results.filter((line) => !line.endsWith("locked"))).toEqual([]);
  // Then it tries to leave by a meta refresh and by setting its location: it goes nowhere.
  await app.waitForTimeout(6000);
  const frames = app.frames().map((frame) => frame.url());
  expect(frames.filter((url) => url.includes("counter.localhost"))).toEqual([]);
  expect({ tcp: counted.tcp, udp: counted.udp }).toEqual({ tcp: [], udp: 0 });
  // The window is where it was.
  await expect(main(app).getByRole("heading", { level: 1 })).toContainText(
    "Shaping",
  );
});
