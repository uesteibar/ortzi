// A video or a sound of a message, his or a bot's, that plays in place. docs/design.md, "Files and
// pictures in a message". The file goes to the app's cache; the player gets it by range from the
// app's own protocol, at an address that names no path.
import { ArrowDownToLine, Check, Maximize, Pause, Play } from 'lucide-react';
import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type KeyboardEvent,
  type PointerEvent,
  type ReactNode,
} from 'react';
import type { FileRef } from '../../core/types';
import { useCore, useCoreStore } from '../core';
import { FileChip, Ring, Told } from './FileChip';
import { useFileWork } from './fileWork';
import { began, clock, ended, whyNot } from './playing';
import { sizeText } from './size';

/** A video of at most this size that is in sight gets its first frame and its length at once. */
const AT_ONCE_BYTES = 20 * 1024 * 1024;
/** How far an arrow key moves in a video or a sound. */
const STEP_SECONDS = 5;
/** The bars of a sound: one fixed shape. */
const BARS = Array.from({ length: 34 }, (_, i) => 5 + Math.abs(Math.sin(i * 1.7) * 15) + (i % 3) * 2);

interface Props {
  itemId: string;
  file: FileRef;
}

/** The address of a file that plays, got when it is wanted. */
function usePlayable(itemId: string, file: FileRef) {
  const store = useCoreStore();
  const conversationId = useCore((s) => s.conversation!.id);
  const [url, setUrl] = useState<string | null>(null);
  const [getting, setGetting] = useState(false);
  const [failed, setFailed] = useState<string | null>(null);
  const asked = useRef(false);
  const get = useCallback(async () => {
    if (asked.current) return;
    asked.current = true;
    setGetting(true);
    setFailed(null);
    const got = await store.media({ conversationId, itemId, fileId: file.id });
    setGetting(false);
    if ('url' in got) setUrl(got.url);
    else {
      asked.current = false;
      setFailed(got.reason);
    }
  }, [store, conversationId, itemId, file.id]);
  return { url, getting, failed, get };
}

/** The time of a player, its length and whether it plays. */
function useTimes(media: React.RefObject<HTMLMediaElement | null>, url: string | null) {
  const [time, setTime] = useState(0);
  const [length, setLength] = useState<number | null>(null);
  const [playing, setPlaying] = useState(false);
  const [broken, setBroken] = useState<string | null>(null);
  useEffect(() => {
    const node = media.current;
    if (!node || !url) return;
    const times = () => setTime(node.currentTime);
    const known = () => Number.isFinite(node.duration) && setLength(node.duration);
    const play = () => {
      began(node);
      setPlaying(true);
    };
    const pause = () => setPlaying(false);
    const broke = () => setBroken(whyNot(node));
    const on: [string, () => void][] = [
      ['timeupdate', times],
      ['seeked', times],
      ['loadedmetadata', known],
      ['durationchange', known],
      ['play', play],
      ['pause', pause],
      ['ended', pause],
      ['error', broke],
    ];
    on.forEach(([name, heard]) => node.addEventListener(name, heard));
    return () => on.forEach(([name, heard]) => node.removeEventListener(name, heard));
  }, [media, url]);
  // Leaving the chat stops it.
  useEffect(() => {
    const node = media.current;
    return () => {
      if (node) ended(node);
    };
  }, [media]);
  return { time, length, playing, broken };
}

/** Moves a player to where a press on its bar was, or by an arrow key. */
function useSeeker(media: React.RefObject<HTMLMediaElement | null>, length: number | null) {
  const to = (seconds: number) => {
    if (media.current && length) media.current.currentTime = Math.max(0, Math.min(length, seconds));
  };
  return {
    onPointerDown(e: PointerEvent<HTMLElement>) {
      const box = e.currentTarget.getBoundingClientRect();
      if (length) to(((e.clientX - box.left) / box.width) * length);
    },
    onKeyDown(e: KeyboardEvent) {
      const by = { ArrowLeft: -STEP_SECONDS, ArrowRight: STEP_SECONDS }[e.key];
      if (by === undefined || !media.current) return;
      e.preventDefault();
      to(media.current.currentTime + by);
    },
  };
}

/** A file that did not play: why, and the chip that opens it as any file. */
function NotPlayed({ itemId, file, why }: Props & { why: string }) {
  return (
    <div className="notplayed">
      <p>{why}</p>
      <FileChip itemId={itemId} file={file} />
    </div>
  );
}

function SaveButton({ itemId, file, className }: Props & { className: string }) {
  const conversationId = useCore((s) => s.conversation!.id);
  const { work, get } = useFileWork({ conversationId, itemId, fileId: file.id });
  return (
    <>
      <button
        type="button"
        className={className}
        aria-label={`Save ${file.name}`}
        disabled={work?.is === 'getting'}
        onClick={(e) => {
          e.stopPropagation();
          void get('save');
        }}
      >
        {work?.is === 'saved' ? <Check size={15} /> : <ArrowDownToLine size={15} />}
      </button>
      <Told work={work} />
    </>
  );
}

export function Video({ itemId, file }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const video = useRef<HTMLVideoElement>(null);
  const { url, getting, failed, get } = usePlayable(itemId, file);
  const { time, length, playing, broken } = useTimes(video, url);
  const videoSeek = useSeeker(video, length);
  const [wanted, setWanted] = useState(false);
  const started = wanted && url !== null;
  const small = file.sizeBytes !== null && file.sizeBytes <= AT_ONCE_BYTES;

  // In sight and small: its first frame and its length at once. It asks by itself once: after a
  // failure only a press asks.
  const askedAtSight = useRef(false);
  useEffect(() => {
    if (!small || !box.current) return;
    const seen = new IntersectionObserver(([entry]) => {
      if (!entry?.isIntersecting || askedAtSight.current) return;
      askedAtSight.current = true;
      seen.disconnect();
      void get();
    });
    seen.observe(box.current);
    return () => seen.disconnect();
  }, [small, get]);
  useEffect(() => {
    if (wanted && url) void video.current?.play().catch(() => {});
  }, [wanted, url]);

  if (broken) return <NotPlayed itemId={itemId} file={file} why={`The video did not play. ${broken}.`} />;
  const press = () => {
    if (!url) {
      setWanted(true);
      void get();
      return;
    }
    setWanted(true);
    const node = video.current!;
    if (node.paused) void node.play().catch(() => {});
    else node.pause();
  };
  const full = () => {
    const node = box.current!;
    if (document.fullscreenElement) void document.exitFullscreen();
    else if (node.requestFullscreen) void node.requestFullscreen();
    else (video.current as HTMLVideoElement & { webkitEnterFullscreen?(): void })?.webkitEnterFullscreen?.();
  };
  const size = file.sizeBytes === null ? null : sizeText(file.sizeBytes);
  let middle: ReactNode = null;
  if (!playing)
    middle = (
      <button
        type="button"
        className="big"
        aria-label={`Play ${file.name}`}
        onClick={(e) => {
          e.stopPropagation();
          press();
        }}
      >
        {getting ? <Ring /> : <Play size={20} fill="currentColor" />}
      </button>
    );
  return (
    <div
      ref={box}
      className={`vid${playing ? ' playing' : ''}${started ? ' started' : ''}`}
      onClick={press}
    >
      {url && (
        // The fragment shows the first frame where WebKit would show none.
        <video ref={video} src={`${url}#t=0.001`} preload="metadata" playsInline />
      )}
      {!url && !small && (
        <span className="vid-name">
          <span className="cut">{file.name}</span>
          {size && <small>{size}</small>}
        </span>
      )}
      {middle}
      {failed && <span className="vid-failed">{failed}</span>}
      {length !== null && !started && <span className="len">{clock(length)}</span>}
      <SaveButton itemId={itemId} file={file} className="vid-save" />
      {started && (
        <div className="ctl" onClick={(e) => e.stopPropagation()}>
          <button type="button" aria-label={playing ? 'Pause' : 'Play'} onClick={press}>
            {playing ? <Pause size={14} /> : <Play size={14} fill="currentColor" />}
          </button>
          <span>{clock(time)}</span>
          <span
            className="seek"
            role="slider"
            tabIndex={0}
            aria-label="Time"
            aria-valuemin={0}
            aria-valuemax={Math.round(length ?? 0)}
            aria-valuenow={Math.round(time)}
            aria-valuetext={`${clock(time)} of ${clock(length ?? 0)}`}
            {...videoSeek}
          >
            <i style={{ width: `${length ? (time / length) * 100 : 0}%` }} />
          </span>
          <span>{clock(length ?? 0)}</span>
          <button type="button" aria-label="Full screen" onClick={full}>
            <Maximize size={14} />
          </button>
        </div>
      )}
    </div>
  );
}

export function Sound({ itemId, file }: Props) {
  const audio = useRef<HTMLAudioElement>(null);
  const { url, getting, failed, get } = usePlayable(itemId, file);
  const { time, length, playing, broken } = useTimes(audio, url);
  const soundSeek = useSeeker(audio, length);
  const [wanted, setWanted] = useState(false);
  useEffect(() => {
    if (wanted && url) void audio.current?.play().catch(() => {});
  }, [wanted, url]);

  if (broken) return <NotPlayed itemId={itemId} file={file} why={`The sound did not play. ${broken}.`} />;
  const press = () => {
    setWanted(true);
    if (!url) return void get();
    const node = audio.current!;
    if (node.paused) void node.play().catch(() => {});
    else node.pause();
  };
  const done = length ? time / length : 0;
  const size = file.sizeBytes === null ? '' : sizeText(file.sizeBytes);
  const said = failed ?? (length === null ? size : clock(playing || time > 0 ? time : length));
  return (
    <div className="snd">
      {url && <audio ref={audio} src={url} preload="auto" />}
      <button
        type="button"
        className="pl"
        aria-label={`${playing ? 'Pause' : 'Play'} ${file.name}`}
        onClick={press}
      >
        {getting ? <Ring /> : playing ? <Pause size={13} /> : <Play size={13} fill="currentColor" />}
      </button>
      <span
        className="wave"
        role="slider"
        tabIndex={0}
        aria-label={`Time of ${file.name}`}
        aria-valuemin={0}
        aria-valuemax={Math.round(length ?? 0)}
        aria-valuenow={Math.round(time)}
        aria-valuetext={`${clock(time)} of ${clock(length ?? 0)}`}
        {...soundSeek}
      >
        {BARS.map((height, i) => (
          <i key={i} className={(i + 0.5) / BARS.length <= done ? 'on' : undefined} style={{ height }} />
        ))}
      </span>
      <small className={failed ? 'bad' : undefined}>{said}</small>
      <SaveButton itemId={itemId} file={file} className="sv" />
    </div>
  );
}
