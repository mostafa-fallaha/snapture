Place OCRS model files in this directory:

- `text-detection.rten`
- `text-recognition.rten`

If you want to use the default locations, fetch the model files into this folder:

```bash
mkdir -p models
curl -fL https://ocrs-models.s3-accelerate.amazonaws.com/text-detection.rten -o models/text-detection.rten
curl -fL https://ocrs-models.s3-accelerate.amazonaws.com/text-recognition.rten -o models/text-recognition.rten
(cd models && sha256sum --check SHA256SUMS)
```

The release build embeds these models. See [NOTICE](NOTICE) for attribution and the model license.
