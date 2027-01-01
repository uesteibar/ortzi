// What moves on a page, for the tests of motion.
import type { Page } from '@playwright/test';

/**
 * From now, for `ms`: the elements that moved (by their classes, with `leaving` for the copy of one
 * that was taken away), and how far the chat stood from its end at the most.
 */
export async function watch(page: Page, ms = 700) {
  await page.evaluate((ms) => {
    const w = window as unknown as { seen: Promise<{ moved: string[]; far: number }> };
    w.seen = new Promise((done) => {
      const moved = new Set<string>();
      let far = 0;
      const start = performance.now();
      const tick = () => {
        for (const motion of document.getAnimations()) {
          const node = (motion.effect as KeyframeEffect | null)?.target;
          if (!(node instanceof Element) || motion.playState !== 'running') continue;
          const bot = node instanceof HTMLElement ? node.dataset.bot : undefined;
          const delay = motion.effect?.getTiming().delay ?? 0;
          if (bot && motion.id === 'arrive') moved.add(`bot ${bot} ${delay}`);
          const name = typeof node.className === 'string' ? node.className : '';
          moved.add(`${name}${node.closest('[data-leaving]') ? ' leaving' : ''}`.trim());
        }
        // As it was painted: after the frame, the size observers included.
        setTimeout(() => {
          const chat = document.querySelector('[data-transcript]');
          if (chat) far = Math.max(far, chat.scrollHeight - chat.scrollTop - chat.clientHeight);
        });
        if (performance.now() - start < ms) requestAnimationFrame(tick);
        else setTimeout(() => done({ moved: [...moved], far }));
      };
      tick();
    });
  }, ms);
  return () =>
    page.evaluate(() => (window as unknown as { seen: Promise<{ moved: string[]; far: number }> }).seen);
}


/** Once what comes or goes has arrived: no motion that ends runs (a sign's endless one may). */
export async function settled(page: Page) {
  await page.waitForFunction(() =>
    document
      .getAnimations()
      .every((motion) => motion.playState !== 'running' || motion.effect?.getTiming().iterations === Infinity),
  );
}
