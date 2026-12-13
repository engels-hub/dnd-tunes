#!/usr/bin/env python3
"""dnd-tunes audio analyzer (on-demand sidecar).

Reads JSON lines on stdin:  {"uri": "...", "url": "<30s preview mp3>"}
Writes JSON lines on stdout: {"uri", "ok", "emb" (base64 float32[1280]), "moodtheme" {tag: p},
                              "instrumental", "aggressive", "relaxed"}  or  {"uri", "ok": false, "error"}
Models are loaded once; the process exits when stdin closes.
"""
import base64, json, os, sys, tempfile, urllib.request

os.environ.setdefault("TF_CPP_MIN_LOG_LEVEL", "3")
import numpy as np                      # noqa: E402
import essentia                         # noqa: E402
essentia.log.infoActive = False
essentia.log.warningActive = False
import essentia.standard as es          # noqa: E402

MODELS = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "models")
m = lambda n: os.path.join(MODELS, n)

def labels(name):
    with open(m(name + ".json")) as f:
        return json.load(f)["classes"]

embedder = es.TensorflowPredictEffnetDiscogs(graphFilename=m("discogs-effnet-bs64-1.pb"), output="PartitionedCall:1")
heads = {
    "moodtheme": (es.TensorflowPredict2D(graphFilename=m("mtg_jamendo_moodtheme-discogs-effnet-1.pb"), output="model/Sigmoid"), labels("mtg_jamendo_moodtheme-discogs-effnet-1")),
    "voice": (es.TensorflowPredict2D(graphFilename=m("voice_instrumental-discogs-effnet-1.pb"), output="model/Softmax"), labels("voice_instrumental-discogs-effnet-1")),
    "aggr": (es.TensorflowPredict2D(graphFilename=m("mood_aggressive-discogs-effnet-1.pb"), output="model/Softmax"), labels("mood_aggressive-discogs-effnet-1")),
    "relax": (es.TensorflowPredict2D(graphFilename=m("mood_relaxed-discogs-effnet-1.pb"), output="model/Softmax"), labels("mood_relaxed-discogs-effnet-1")),
}

def head(name, frames):
    model, cls = heads[name]
    p = model(frames).mean(axis=0)
    return dict(zip(cls, (round(float(x), 4) for x in p)))

def analyze(path):
    audio = es.MonoLoader(filename=path, sampleRate=16000, resampleQuality=4)()
    if len(audio) < 16000 * 3:
        raise ValueError("audio too short")
    frames = embedder(audio)                       # (n_patches, 1280)
    emb = frames.mean(axis=0).astype(np.float32)
    return {
        "emb": base64.b64encode(emb.tobytes()).decode(),
        "moodtheme": head("moodtheme", frames),
        "instrumental": head("voice", frames)["instrumental"],
        "aggressive": head("aggr", frames)["aggressive"],
        "relaxed": head("relax", frames)["relaxed"],
    }

def main():
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        job = json.loads(line)
        out = {"uri": job.get("uri"), "ok": False}
        tmp = None
        try:
            fd, tmp = tempfile.mkstemp(suffix=".mp3")
            os.close(fd)
            req = urllib.request.Request(job["url"], headers={"User-Agent": "dnd-tunes-analyzer"})
            with urllib.request.urlopen(req, timeout=30) as r, open(tmp, "wb") as f:
                f.write(r.read(5_000_000))
            out.update(analyze(tmp), ok=True)
        except Exception as ex:  # report and continue with the next track
            out["error"] = f"{type(ex).__name__}: {ex}"
        finally:
            if tmp and os.path.exists(tmp):
                os.unlink(tmp)
        sys.stdout.write(json.dumps(out) + "\n")
        sys.stdout.flush()

if __name__ == "__main__":
    main()
