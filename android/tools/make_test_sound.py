"""Write a speech-like test sound: syllables of changing loudness, for the sound-enabled emulator.

Usage: /usr/bin/python3 make_test_sound.py OUTPUT.wav
"""

import array
import math
import sys
import wave

RATE = 48_000
SYLLABLE_SECONDS = 0.22
GAP_SECONDS = 0.06
# Peak of each syllable as a part of full scale, from quiet speech to loud speech. The emulator
# adds about 6 dB, so none is above half.
PEAKS = (0.02, 0.15, 0.06, 0.35, 0.1, 0.22, 0.04, 0.45)
REPEATS = 5
PITCH_HZ = 140
HARMONICS = (1.0, 0.6, 0.45, 0.3, 0.2)


def syllable(peak):
    count = int(RATE * SYLLABLE_SECONDS)
    scale = peak * 32_767 / sum(HARMONICS)
    for i in range(count):
        envelope = math.sin(math.pi * i / count)
        value = sum(
            weight * math.sin(2 * math.pi * PITCH_HZ * (n + 1) * i / RATE)
            for n, weight in enumerate(HARMONICS)
        )
        yield int(scale * envelope * value)


def main(path):
    samples = array.array("h")
    for _ in range(REPEATS):
        for peak in PEAKS:
            samples.extend(syllable(peak))
            samples.extend([0] * int(RATE * GAP_SECONDS))
    with wave.open(path, "wb") as out:
        out.setnchannels(1)
        out.setsampwidth(2)
        out.setframerate(RATE)
        out.writeframes(samples.tobytes())


if __name__ == "__main__":
    main(sys.argv[1])
