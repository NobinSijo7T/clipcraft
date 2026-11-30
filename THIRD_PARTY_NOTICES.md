# Third-Party Notices

ClipCraft may include the third-party model assets listed below. These assets are separate from ClipCraft's own source code and are provided under their respective upstream terms. Nothing in this file changes the licence of ClipCraft itself.

This notice covers the model assets currently planned for distribution. Update it whenever a model, model revision, runtime, or other third-party component is added, removed, or replaced.

## 1. All-MiniLM-L6-v2 (semantic search)

- **Component:** `all-MiniLM-L6-v2` sentence-embedding model, including the ONNX model and tokenizer/configuration files used by ClipCraft.
- **Upstream ONNX distribution:** [Xenova/all-MiniLM-L6-v2](https://huggingface.co/Xenova/all-MiniLM-L6-v2)
- **Base model:** [sentence-transformers/all-MiniLM-L6-v2](https://huggingface.co/sentence-transformers/all-MiniLM-L6-v2)
- **Licence declared by the upstream model repository:** Apache License 2.0.
- **Licence text:** <https://www.apache.org/licenses/LICENSE-2.0>
- **Files used by ClipCraft:** ONNX weights and the associated tokenizer and configuration files under `assets/models/semantic/all-minilm-l6-v2/`.
- **SHA-256 (`model_quantized.onnx`):** `afdb6f1a0e45b715d0bb9b11772f032c399babd23bfc31fed1c170afc848bdb1`.

The Xenova repository describes its model as an ONNX-compatible version of the Sentence Transformers model. Preserve the upstream model information and notices when copying or redistributing these files. Record the exact Hugging Face commit/revision used for each release; do not rely on a moving `main` branch for reproducible builds.

## 2. PP-OCRv5 Mobile (image text extraction)

- **Components:** PP-OCRv5 Mobile text-detection model and English text-recognition model.
- **Upstream project:** [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR)
- **Model documentation:** [PaddleOCR OCR pipeline documentation](https://www.paddleocr.ai/main/en/version3.x/pipeline_usage/OCR.html)
- **Detection model archive:** [PP-OCRv5_mobile_det_infer.tar](https://paddle-model-ecology.bj.bcebos.com/paddlex/official_inference_model/paddle3.0.0/PP-OCRv5_mobile_det_infer.tar)
- **English recognition model archive:** [en_PP-OCRv5_mobile_rec_infer.tar](https://paddle-model-ecology.bj.bcebos.com/paddlex/official_inference_model/paddle3.0.0/en_PP-OCRv5_mobile_rec_infer.tar)
- **PaddleOCR project licence:** Apache License 2.0, as stated by the upstream PaddleOCR repository.
- **Project licence text:** <https://github.com/PaddlePaddle/PaddleOCR/blob/main/LICENSE>
- **Files used by ClipCraft:** Extracted detection and recognition model files under `assets/models/ocr/pp-ocrv5/`.

**Distribution check required:** The PaddleOCR source repository is licensed under Apache 2.0, but the project-level licence statement alone does not prove that every separately hosted model artifact has identical terms. Before shipping these two model archives or their extracted weights in ClipCraft RPM/DEB packages, verify the licence and any attribution/NOTICE files that apply specifically to the downloaded model artifacts. Preserve and include those files. If the applicable model-artifact terms cannot be confirmed, do not bundle or redistribute the weights until they have been confirmed.

## 3. Required distribution practices

When distributing ClipCraft with any of the model assets above:

1. Include this `THIRD_PARTY_NOTICES.md` in the source repository and in the installed package documentation where practical.
2. Include the applicable full Apache-2.0 licence text and all upstream copyright, attribution, and NOTICE files required for the assets actually shipped. Do not replace an upstream licence or NOTICE file with this summary.
3. Preserve model cards, metadata, and any model-specific terms that accompany the exact downloaded revisions.
4. Record the exact upstream repository revision or immutable download version and the SHA-256 checksum of each distributed model file in the release/build metadata.
5. Update this file when model files, revisions, sources, or licences change.
6. Keep third-party licences separate from ClipCraft's own licence. A third-party model's licence does not automatically apply to ClipCraft's source code.

## 4. Semantic inference runtime

- **Rust crate:** `fastembed` (Apache-2.0), used to run the local user-supplied ONNX model and tokenize/embed text.
- **ONNX Runtime:** provided through the `ort` crate's downloaded CPU binaries (MIT), linked into the application build. Model weights remain separate files under `/usr/share/clipcraft/models/`.
- **Tokenizer crate:** `tokenizers` (Apache-2.0), used to split long text within the model token limit.
- Clipboard text and model inputs remain local; semantic search does not call a network service.

## 5. Third-party runtime and library dependencies

This file currently documents the model assets listed above. It is **not** a complete inventory of ClipCraft's Rust crates, system libraries, inference runtimes, or other bundled dependencies. Generate and review a dependency inventory (including transitive dependencies) for each release, and include any additional notices required by those components.

---

*Last reviewed: 2026-11-30*
