"""How well "hey turbo" is caught, and how often other speech is taken for it: the same loop as Ear.kt, on the clips of make.py.
python measure.py <vosk model folder>"""
import json, os, pickle, sys
from multiprocessing import Pool
import numpy as np
from vosk import KaldiRecognizer, Model, SetLogLevel
SetLogLevel(-1)
here = os.path.dirname(os.path.abspath(__file__))
pos, near, talk = pickle.load(open("clips.pkl", "rb"))
M = Model(sys.argv[1])
W = json.load(open(f"{here}/../../packs/en.json"))["wake"]; PHRASE = W["phrase"]; WORDS = json.dumps([PHRASE] + W["decoys"] + ["[unk]"])

def noisy(a, snr, rng):
    if snr is None: return a
    n = np.convolve(rng.standard_normal(len(a)), np.ones(8) / 8, "same")
    return a + n * np.sqrt((a ** 2).mean()) / np.sqrt((n ** 2).mean()) / 10 ** (snr / 20)
def wakes(rec, a, need, sure):
    b = (np.clip(np.concatenate([np.zeros(4800), a, np.zeros(16000)]), -1, 1) * 32767).astype("<i2").tobytes(); hits = 0
    for i in range(0, len(b), 3200):
        done = rec.AcceptWaveform(b[i:i + 3200]); r = json.loads(rec.Result() if done else rec.PartialResult())
        there = PHRASE in r.get("text", "") if done else r.get("partial", "").endswith(PHRASE)
        hits = hits + 1 if there else 0
        if hits >= need or (done and there):
            if not done: r = json.loads(rec.FinalResult())
            w = r.get("result", []); ok = any(f'{x["word"]} {y["word"]}' == PHRASE and min(x["conf"], y["conf"]) >= sure for x, y in zip(w, w[1:]))
            rec.Reset(); hits = 0
            if ok: return i / 32000 + .1
    rec.Reset()
def run(job):
    kind, snr, need, sure = job; rng = np.random.default_rng(1); rec = KaldiRecognizer(M, 16000, WORDS); rec.SetWords(True)
    clips = {"hey turbo": pos, "sounds like it": near, "an hour of talk": talk}[kind]
    n = sum(wakes(rec, noisy(c, snr, rng), need, sure) is not None for c in clips)
    return f"waits {need}, sure {sure}: {kind}, {'clean' if snr is None else f'{snr} dB noise'}: {n} of {len(clips)}"
if __name__ == "__main__":
    with Pool(7) as p:
        for line in p.imap(run, [(k, s, n, c) for n, c in ((3, .6), (4, .6), (5, .6), (6, .6), (4, .9)) for k, s in (("hey turbo", None), ("hey turbo", 5), ("sounds like it", None), ("an hour of talk", None), ("an hour of talk", 10))]): print(line, flush=True)
