"""Build the local zh/en Model2Vec subset from the pinned MinishLab files."""
import json
from pathlib import Path
import re
import struct
import sys

import numpy as np

ROOT = Path(__file__).resolve().parent
SOURCE = Path(sys.argv[1])


def keep(idx, token):
    # Retain the BGE Unigram boundaries, Han pieces, frequent English words
    # and common lowercase subwords. The app lowercases prior to inference.
    return (
        idx in (0, 1)
        or token == "▁"
        or re.fullmatch("▁?[一-鿿]+", token)
        or (idx < 70_000 and re.fullmatch("▁[a-z]+", token))
        or (idx < 8_000 and re.fullmatch("[a-z]+", token))
    )


tokenizer = json.loads((SOURCE / "tokenizer.json").read_text(encoding="utf-8"))
vocab = tokenizer["model"]["vocab"][:250_000]
indices = [i for i, (token, _) in enumerate(vocab) if keep(i, token)]
tokenizer["model"]["vocab"] = [vocab[i] for i in indices]
(ROOT / "tokenizer.json").write_text(
    json.dumps(tokenizer, ensure_ascii=False, separators=(",", ":")) + "\n",
    encoding="utf-8",
)

# Read just the selected prefix of the source tensor.
source = SOURCE / "model.safetensors"
with source.open("rb") as f:
    size, = struct.unpack("<Q", f.read(8))
    tensor = json.loads(f.read(size))["embeddings"]
    assert tensor["dtype"] == "F32" and tensor["shape"] == [500353, 256]
    assert tensor["data_offsets"][0] == 0
table = np.memmap(source, dtype="<f4", offset=8 + size, mode="r", shape=(len(vocab), 256))
values = table[indices]
# Unknown text, whitespace and punctuation must not generate a match.
for row, idx in enumerate(indices):
    if idx in (0, 1) or vocab[idx][0] == "▁":
        values[row] = 0
scales = (np.max(np.abs(values), axis=1) / np.float32(127)).astype("<f4")
scales[scales == 0] = 1
quantized = np.rint(values / scales[:, None]).astype("i1")
header = {
    "embeddings": dict(dtype="I8", shape=list(quantized.shape), data_offsets=[0, quantized.nbytes]),
    "weights": dict(dtype="F32", shape=list(scales.shape),
                    data_offsets=[quantized.nbytes, quantized.nbytes + scales.nbytes]),
}
raw = json.dumps(header, separators=(",", ":")).encode()
raw += b" " * (-len(raw) % 8)
with (ROOT / "model.safetensors").open("wb") as f:
    f.write(struct.pack("<Q", len(raw)))
    f.write(raw)
    f.write(quantized.tobytes())
    f.write(scales.tobytes())
print(f"{len(indices)} tokens, {quantized.shape[1]} dimensions")
