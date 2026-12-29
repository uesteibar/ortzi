// The web view's own recorder: the microphone, what it hears and how loud that is now.

export interface Audio {
  audioBase64: string;
  /** What the web view recorded in. */
  mimeType: string;
}

/** One recording that runs. */
export interface Recorder {
  /** The loudness of the input now, 0 to 1. */
  level(): number;
  /** Ends it, releases the microphone and gives what was heard. */
  stop(): Promise<Audio>;
  /** Ends it and releases the microphone. */
  cancel(): void;
}

/** Speech is far below full scale: this lets it fill the waveform. */
const GAIN = 4;
const SAMPLES = 512;
/** The samples of the analyser are bytes around this value. */
const SILENCE = 128;
const BASE64_MARK = ';base64,';

const base64 = (blob: Blob) =>
  new Promise<string>((done, fail) => {
    const reader = new FileReader();
    reader.onload = () => {
      const url = String(reader.result);
      done(url.slice(url.indexOf(BASE64_MARK) + BASE64_MARK.length));
    };
    reader.onerror = () => fail(reader.error);
    reader.readAsDataURL(blob);
  });

function record(stream: MediaStream, context: AudioContext): Recorder {
  const analyser = context.createAnalyser();
  analyser.fftSize = SAMPLES;
  context.createMediaStreamSource(stream).connect(analyser);
  void context.resume();
  const samples = new Uint8Array(SAMPLES);

  const media = new MediaRecorder(stream);
  const chunks: Blob[] = [];
  media.ondataavailable = (event) => void chunks.push(event.data);
  // It also stops by itself when the input goes away.
  const stopped = new Promise<void>((done) => {
    media.onstop = () => done();
  });
  media.start();

  const end = () => {
    if (media.state !== 'inactive') media.stop();
  };
  const release = () => {
    for (const track of stream.getTracks()) track.stop();
    void context.close();
  };

  return {
    level() {
      analyser.getByteTimeDomainData(samples);
      let sum = 0;
      for (const sample of samples) sum += ((sample - SILENCE) / SILENCE) ** 2;
      return Math.min(1, Math.sqrt(sum / samples.length) * GAIN);
    },
    async stop() {
      end();
      await stopped;
      release();
      const mimeType = media.mimeType || (chunks[0]?.type ?? '');
      return { audioBase64: await base64(new Blob(chunks)), mimeType };
    },
    cancel() {
      end();
      release();
    },
  };
}

/** Rejects when the microphone is refused or missing. */
export async function openMicrophone(): Promise<Recorder> {
  // Made on the press: WebKit keeps silent a context that is made later.
  const context = new AudioContext();
  let stream: MediaStream | undefined;
  try {
    stream = await navigator.mediaDevices.getUserMedia({ audio: true });
    return record(stream, context);
  } catch (error) {
    for (const track of stream?.getTracks() ?? []) track.stop();
    void context.close();
    throw error;
  }
}
