Place OCRS model files in this directory:

- `text-detection.rten`
- `text-recognition.rten`

From the repository root, run the download script. It fetches the models from
the [BARAS mirror](https://github.com/baras-app/ocr-models) and checks them
against `SHA256SUMS` before installing them.

```bash
bash scripts/download-ocr-models.sh
```

The release build embeds these models. See [NOTICE](NOTICE) for attribution and the model license.
