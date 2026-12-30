"""Embedded helper. Only setup loads weights over the network."""
import os
import sys

kind, mode, language = sys.argv[1:]
if mode != "setup":
    os.environ["HF_HUB_OFFLINE"] = "1"

import numpy as np
import onnxruntime as rt

rt.disable_telemetry_events()

if kind == "parakeet":
    import onnx_asr

    options = rt.SessionOptions()
    options.intra_op_num_threads = 4
    model = onnx_asr.load_model(
        "nemo-parakeet-tdt-0.6b-v3", quantization="int8",
        providers=["CPUExecutionProvider"], sess_options=options,
    )
else:
    from faster_whisper import WhisperModel

    model = WhisperModel(
        {"whisper-small": "small", "whisper-turbo": "turbo"}[kind],
        device="cpu", compute_type="int8", cpu_threads=4, local_files_only=mode != "setup",
    )

if mode == "recognize":
    audio = np.frombuffer(sys.stdin.buffer.read(), dtype="<f4")
    if kind == "parakeet":
        # Cut at the quietest 100 ms near the boundary for long recordings.
        parts = []
        while audio.size > 30 * 16000:
            region = audio[24 * 16000:30 * 16000].reshape(-1, 1600)
            end = 24 * 16000 + int(np.argmin(np.mean(region**2, axis=1))) * 1600 + 800
            parts.append(model.recognize(audio[:end], sample_rate=16000))
            audio = audio[end:]
        parts.append(model.recognize(audio, sample_rate=16000))
        text = " ".join(parts)
    else:
        segments, _ = model.transcribe(audio, language=language, beam_size=3,
                                       condition_on_previous_text=False, vad_filter=True)
        text = "".join(s.text for s in segments)
    sys.stdout.buffer.write(text.strip().encode("utf-8"))
