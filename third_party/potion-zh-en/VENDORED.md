# On-device memory embeddings

The client embeds a Chinese/English subset of MinishLab's MIT-licensed
[Potion multilingual 128M](https://huggingface.co/minishlab/potion-multilingual-128M/tree/73908c3438cf03b6a01bcb9611d62b23d0726f08).
This is a modified static embedding model, not the original multilingual model.
The tokenizer keeps the Unigram scores and normalization pipeline. The 32,923
retained pieces have 256-dimensional int8 vectors with per-row float32 scales.
Special tokens and the standalone word boundary contribute zero.

To rebuild, download `tokenizer.json` and `model.safetensors` from the revision
above into a separate directory. Run from the repository root with Python 3
and NumPy:

```sh
python3 third_party/potion-zh-en/pack.py /path/to/download
```

Commit both outputs together. The app uses Model2Vec locally, with no model
downloads at build time or on the phone. Recheck the [retrieval contract](../../docs/architecture/personal-agent.md)
and the Rust recall tests after changing the vocabulary or weights.
