// A bot's HTML in the chat: a widget where the file stands, and a page that it opened, over the
// window. Each runs locked in a frame of its own origin, which the core's policy keeps off the
// network and the app keeps off its bridge. Its one door is a message: its size, what it asks the
// bot, what was kept from it and a link that he pressed. Each is checked here.
// docs/design.md, "A bot's HTML".
import { AppWindow, ArrowDownToLine, Check, Globe, X } from "lucide-react";
import {
  useContext,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import type { FileOf, Locked, WidgetTheme } from "../../core/transport";
import type { FileRef, Page } from "../../core/types";
import { useCore, useCoreStore } from "../core";
import { dragStrip } from "../frame";
import { pageViewer, type PageShown } from "../screen";
import { Swap } from "../Swap";
import { useEscape } from "../useEscape";
import { FileChip, Ring, Told, told } from "./FileChip";
import { useFileWork } from "./fileWork";
import { Grown } from "./Parts";

/** The height of a widget, in px: it follows its content between these. */
export const LOWEST = 120;
export const HIGHEST = 1200;
/** The longest message that a widget may send, as the core counts it. */
const LONGEST = 500;
const NOT_PRESSED = "Press a button in it to ask";
const TOO_LONG = `It is longer than ${LONGEST} characters`;
const NOT_A_WIDGET = "Only a widget in a reply can ask the bot";
/** A host as the core allows one: a name with a dot, and a port. */
const HOST =
  /^(?=.{1,253}(?::\d{1,5})?$)[a-z0-9-]+(\.[a-z0-9-]+)+(:\d{1,5})?$/i;

/** The hosts that he allowed, by file, until the app starts again. */
const allowed = new Map<string, readonly string[]>();
/** What each file showed last: a widget that comes back into sight shows the same, as high. */
const shownBefore = new Map<
  string,
  { asked: string; got: Promise<Locked | { reason: string }> }
>();
const heightBefore = new Map<string, number>();
const listeners = new Set<() => void>();

const fileKey = (of: FileOf) => `${of.conversationId}\n${of.fileId}`;

function useAllowed(of: FileOf): [readonly string[], (host: string) => void] {
  const key = fileKey(of);
  const [, draw] = useState(0);
  useEffect(() => {
    const listener = () => draw((n) => n + 1);
    listeners.add(listener);
    return () => void listeners.delete(listener);
  }, []);
  const allow = (host: string) => {
    allowed.set(key, [...(allowed.get(key) ?? []), host]);
    for (const listener of listeners) listener();
  };
  return [allowed.get(key) ?? [], allow];
}

/** How the chat looks now, from the window's own tokens. */
function theme(): WidgetTheme {
  const style = getComputedStyle(document.documentElement);
  const token = (name: string) => style.getPropertyValue(name).trim();
  return {
    foreground: token("--ink"),
    mutedForeground: token("--ink3"),
    accent: token("--ink2"),
    border: token("--line"),
    card: token("--sunk"),
    font: token("--font"),
    dark: style.colorScheme === "dark",
  };
}

/** Where a frame loads the file, locked: got again when `reads` or what he allowed changes, and
 *  kept when it is the same file with the same hosts, so that the frame does not load again. */
function useLocked(of: FileOf, reads: number, hosts: readonly string[]) {
  const store = useCoreStore();
  const key = `${fileKey(of)}\n${of.itemId}`;
  const asked = `${reads}\n${hosts.join(" ")}`;
  const [shown, setShown] = useState<
    (Locked & { hosts: string }) | { reason: string } | null
  >(null);
  useEffect(() => {
    let live = true;
    let before = shownBefore.get(key);
    if (before?.asked !== asked) {
      before = { asked, got: store.widget(of, theme(), hosts) };
      shownBefore.set(key, before);
    }
    const hostsNow = hosts.join(" ");
    void before.got.then((got) => {
      if (!live) return;
      setShown((was) => {
        if ("reason" in got) return got;
        const same =
          was &&
          "digest" in was &&
          was.digest === got.digest &&
          was.hosts === hostsNow;
        return same ? was : { ...got, hosts: hostsNow };
      });
    });
    return () => {
      live = false;
    };
    // `of` and `hosts` are in `key` and `asked`.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, asked, store]);
  return shown;
}

/** Whether the frame has just been pressed: a script that runs by itself has no press. */
function pressedIn(frame: HTMLIFrameElement) {
  const activation = (navigator as { userActivation?: { isActive: boolean } })
    .userActivation;
  return activation?.isActive === true && document.activeElement === frame;
}

/** Opens a page of the web in the system's browser, as a link of a reply does. */
function openOutside(href: string) {
  const link = document.createElement("a");
  link.href = href;
  link.target = "_blank";
  link.rel = "noopener noreferrer";
  document.body.append(link);
  link.click();
  link.remove();
}

interface Blocked {
  host: string;
  secure: boolean;
}

interface FrameProps {
  url: string;
  title: string;
  className: string;
  height?: number;
  /** Asks the bot, or says why not. */
  ask(text: string): Promise<string | null>;
  onSize?(height: number): void;
  onBlocked(blocked: Blocked): void;
  onAsked(refused: string | null): void;
}

/** The frame of a locked page, and its door. */
function Frame({
  url,
  title,
  className,
  height,
  ask,
  onSize,
  onBlocked,
  onAsked,
}: FrameProps) {
  const frame = useRef<HTMLIFrameElement>(null);
  const said = useRef({ ask, onSize, onBlocked, onAsked });
  useLayoutEffect(() => {
    said.current = { ask, onSize, onBlocked, onAsked };
  });
  useEffect(() => {
    const heard = (event: MessageEvent) => {
      const node = frame.current;
      if (!node || event.source === null || event.source !== node.contentWindow)
        return;
      const data: unknown = event.data;
      if (typeof data !== "object" || data === null) return;
      const message = data as Record<string, unknown>;
      const { ask, onSize, onBlocked, onAsked } = said.current;
      switch (message.ortzi) {
        case "size":
          if (
            typeof message.height === "number" &&
            Number.isFinite(message.height)
          )
            onSize?.(message.height);
          return;
        case "blocked":
          if (typeof message.host === "string" && HOST.test(message.host))
            onBlocked({
              host: message.host.toLowerCase(),
              secure: message.secure === true,
            });
          return;
        case "link":
          if (
            typeof message.href === "string" &&
            /^https?:\/\//i.test(message.href) &&
            pressedIn(node)
          )
            openOutside(message.href);
          return;
        case "send": {
          const { id, text } = message;
          if (
            typeof id !== "number" ||
            !Number.isSafeInteger(id) ||
            typeof text !== "string"
          )
            return;
          const refused =
            text.length > LONGEST
              ? TOO_LONG
              : pressedIn(node)
                ? null
                : NOT_PRESSED;
          void (refused ? Promise.resolve(refused) : ask(text)).then(
            (error) => {
              node.contentWindow?.postMessage(
                { ortzi: "sent", id, ok: error === null, error },
                "*",
              );
              onAsked(error);
            },
          );
        }
      }
    };
    window.addEventListener("message", heard);
    return () => window.removeEventListener("message", heard);
  }, []);
  return (
    <iframe
      ref={frame}
      className={className}
      src={url}
      title={title}
      sandbox="allow-scripts"
      allow=""
      referrerPolicy="no-referrer"
      loading="eager"
      style={height === undefined ? undefined : { height }}
    />
  );
}

/** What was kept from it, and how he lets it in; and why the bot was not asked. */
function Lines({
  blocked,
  allow,
  refused,
}: {
  blocked: readonly Blocked[];
  allow(host: string): void;
  refused: string | null;
}) {
  return (
    <>
      {blocked.map(({ host, secure }) => (
        <p key={host} className="wgl-l">
          <span className="cut">Needs {host}</span>
          {secure ? (
            <>
              {" · "}
              <button
                type="button"
                onClick={() => allow(host)}
                aria-label={`Allow ${host}`}
              >
                Allow
              </button>
            </>
          ) : (
            " · not https"
          )}
        </p>
      ))}
      <p className="wgl-l" role="status">
        {refused}
      </p>
    </>
  );
}

/** The loads that were kept from a frame, once each, less those that he allowed since. */
function useBlocked(hosts: readonly string[]) {
  const [blocked, setBlocked] = useState<readonly Blocked[]>([]);
  const add = (one: Blocked) =>
    setBlocked((was) =>
      was.some((b) => b.host === one.host) ? was : [...was, one],
    );
  return [blocked.filter((b) => !hosts.includes(b.host)), add] as const;
}

const clamp = (height: number) =>
  Math.min(HIGHEST, Math.max(LOWEST, Math.ceil(height)));

/** A bot's HTML where the file stands in its reply, live. It follows the height of its content. */
export function Widget({
  itemId,
  file,
  reads,
}: {
  itemId: string;
  file: FileRef;
  reads: number;
}) {
  const store = useCoreStore();
  const conversationId = useCore((s) => s.conversation!.id);
  const of = { conversationId, itemId, fileId: file.id };
  const [hosts, allow] = useAllowed(of);
  const shown = useLocked(of, reads, hosts);
  const place = `${fileKey(of)}\n${itemId}`;
  const [height, setHeight] = useState(() => heightBefore.get(place) ?? LOWEST);
  const [blocked, block] = useBlocked(hosts);
  const [refused, setRefused] = useState<string | null>(null);
  const grown = useContext(Grown);
  useLayoutEffect(() => {
    heightBefore.set(place, height);
    grown();
  }, [height, place, grown]);
  if (shown && "reason" in shown)
    return <FileChip itemId={itemId} file={file} />;
  const ask = async (text: string) => {
    const answer = await store.attempt({
      method: "widgetSend",
      params: { conversationId, itemId, text },
    });
    return "reason" in answer ? answer.reason : null;
  };
  return (
    <div className="wgl">
      {shown ? (
        <Frame
          url={shown.url}
          title={file.name}
          className="wgl-f"
          height={height}
          ask={ask}
          onSize={(h) => setHeight(clamp(h))}
          onBlocked={block}
          onAsked={setRefused}
        />
      ) : (
        <div
          className="wgl-f"
          style={{ height }}
          aria-label={`${file.name}, loading`}
        />
      )}
      <Lines blocked={blocked} allow={allow} refused={refused} />
    </div>
  );
}

/** The save button of a page. */
function SavePage({
  of,
  label,
  inWords,
}: {
  of: FileOf;
  label: string;
  inWords: boolean;
}) {
  const { work, get, stop } = useFileWork(of);
  const busy = work?.is === "getting";
  const icon = busy ? (
    <Ring />
  ) : work?.is === "saved" ? (
    <Check size={15} />
  ) : (
    <ArrowDownToLine size={15} />
  );
  return (
    <>
      <button
        type="button"
        className={inWords ? "vw-b" : "bf-s"}
        aria-label={busy ? "Stop" : inWords ? undefined : `Save ${label}`}
        onClick={() => (busy ? stop() : void get("save"))}
      >
        <Swap name={busy ? "busy" : (work?.is ?? "save")}>{icon}</Swap>
        {inWords && <span>{told(work) ?? "Save"}</span>}
      </button>
      <Told work={work} />
    </>
  );
}

/** A page that the bot opened, where it opened it. An HTML file opens over the window. */
export function PageCard({ itemId, page }: { itemId: string; page: Page }) {
  const conversationId = useCore((s) => s.conversation!.id);
  const { label, kind } = page;
  switch (kind.type) {
    case "file":
      return <FileChip itemId={itemId} file={kind.file} />;
    case "html": {
      const of = { conversationId, itemId, fileId: kind.file.id };
      return (
        <div className="bf">
          <button
            type="button"
            className="bf-m"
            aria-label={`Open ${label}, page`}
            onClick={(event) =>
              pageViewer.set({
                of,
                label,
                file: kind.file,
                from: event.currentTarget,
              })
            }
          >
            <AppWindow size={16} aria-hidden="true" />
            <span className="bf-n cut">{label}</span>
            <small>Page</small>
          </button>
          <SavePage of={of} label={label} inWords={false} />
        </div>
      );
    }
    case "web":
      return (
        <div className="bf">
          <a
            className="bf-m"
            href={kind.address}
            target="_blank"
            rel="noopener noreferrer"
          >
            <Globe size={16} aria-hidden="true" />
            <span className="bf-n cut">{label}</span>
            <small className="cut">{hostOf(kind.address)}</small>
          </a>
        </div>
      );
    case "local":
      return (
        <div className="bf">
          <span className="bf-m" title={kind.address}>
            <Globe size={16} aria-hidden="true" />
            <span className="bf-n cut">{label}</span>
            <small className="cut">On the gateway’s machine</small>
          </span>
        </div>
      );
  }
}

const hostOf = (address: string) => {
  try {
    return new URL(address).host;
  } catch {
    return address;
  }
};

const close = () => pageViewer.set(null);

function PageWindow({ shown }: { shown: PageShown }) {
  const { of, label, file, from } = shown;
  const dialog = useRef<HTMLDialogElement>(null);
  const [hosts, allow] = useAllowed(of);
  const page = useLocked(of, 0, hosts);
  const [blocked, block] = useBlocked(hosts);
  const [refused, setRefused] = useState<string | null>(null);
  useEscape(true, close, true);
  useEffect(() => {
    const node = dialog.current!;
    node.showModal();
    node.focus();
    return () => {
      node.close();
      from.focus({ preventScroll: true });
    };
  }, [from]);
  return (
    <dialog
      className="vw dv"
      ref={dialog}
      tabIndex={-1}
      aria-label={label}
      onCancel={(event) => {
        event.preventDefault();
        close();
      }}
    >
      <header {...dragStrip}>
        <span className="vw-n">
          <b className="cut">{label}</b>
          <small>Page</small>
        </span>
        <SavePage of={of} label={label} inWords />
        <button
          type="button"
          className="vw-b"
          aria-label="Close"
          onClick={close}
        >
          <X size={17} aria-hidden="true" />
        </button>
      </header>
      <div className="dv-s">
        {page && "reason" in page ? (
          <FileChip itemId={of.itemId} file={{ ...file, gone: page.reason }} />
        ) : (
          page && (
            <Frame
              url={page.url}
              title={label}
              className="dv-doc"
              ask={() => Promise.resolve(NOT_A_WIDGET)}
              onBlocked={block}
              onAsked={setRefused}
            />
          )
        )}
        <div className="dv-l">
          <Lines blocked={blocked} allow={allow} refused={refused} />
        </div>
      </div>
    </dialog>
  );
}

/** The page that he opened, over the window. Esc closes it. */
export function PageViewer() {
  const shown = pageViewer.use();
  return (
    shown && (
      <PageWindow
        key={`${shown.of.itemId}\n${shown.of.fileId}`}
        shown={shown}
      />
    )
  );
}
