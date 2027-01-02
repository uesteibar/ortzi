// What plays in the chat: one thing at a time, and nothing while Ortzi is not in front.
// docs/design.md, "Files and pictures in a message".
import type { FileRef } from '../../core/types';

let current: HTMLMediaElement | null = null;
let heard = false;

const stop = () => current?.pause();

/** It began to play: what played before stops. */
export function began(media: HTMLMediaElement) {
  if (current && current !== media) current.pause();
  current = media;
  if (heard) return;
  heard = true;
  document.addEventListener('visibilitychange', () => document.hidden && stop());
  // Another app came to the front.
  window.addEventListener('blur', stop);
}

export function ended(media: HTMLMediaElement) {
  media.pause();
  if (current === media) current = null;
}

/** The endings that this app tries to play. The web view says of each type whether it plays it:
 *  WebKit on the Mac plays MP4, QuickTime and MP3/AAC/WAV, and its answer for Ogg, Opus and WebM
 *  depends on the version of macOS. */
const VIDEO = new Set(['mp4', 'm4v', 'mov', 'webm']);
const SOUND = new Set(['mp3', 'm4a', 'aac', 'wav', 'ogg', 'oga', 'opus', 'flac', 'weba']);

/** A video or a sound that the system's player plays here. `null`: a chip, as any file. */
export function playsAs(file: FileRef): 'video' | 'sound' | null {
  if (file.gone !== null) return null;
  const ending = file.name.includes('.') ? file.name.split('.').pop()!.toLowerCase() : '';
  const kind = VIDEO.has(ending) ? 'video' : SOUND.has(ending) ? 'sound' : null;
  if (!kind) return null;
  const probe = document.createElement(kind === 'video' ? 'video' : 'audio');
  return probe.canPlayType(file.mimeType) ? kind : null;
}

/** Why a player stopped, in words. */
export function whyNot(media: HTMLMediaElement): string {
  switch (media.error?.code) {
    case MediaError.MEDIA_ERR_SRC_NOT_SUPPORTED:
      return 'Its format does not play here';
    case MediaError.MEDIA_ERR_DECODE:
      return 'It could not be decoded';
    default:
      return 'It did not load';
  }
}

/** `1:05`. */
export const clock = (seconds: number) => {
  const whole = Math.max(0, Math.floor(Number.isFinite(seconds) ? seconds : 0));
  const hours = Math.floor(whole / 3600);
  const minutes = Math.floor((whole % 3600) / 60);
  const rest = String(whole % 60).padStart(2, '0');
  return hours ? `${hours}:${String(minutes).padStart(2, '0')}:${rest}` : `${minutes}:${rest}`;
};
