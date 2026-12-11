# 10: Capture with OCR and model downloads on Windows

**What to build:** Delimiting a screen area on Windows produces a Capture ending in the Popup: OCR runs the bundled small PP-OCRv6 ONNX models through oar-ocr on static ONNX Runtime, the OCR text flows into the same Actions and result window, and Copy image puts the Capture on the clipboard. Settings offers downloading the tiny and medium model pairs from the upstream registry with SHA-256 verification and switching the active model.

**Blocked by:** 06: Selection Popup with Actions on Windows.

**Status:** ready-for-agent

- [ ] Delimiting an area over Spanish/English screen text shows the Popup; OCR returns readable text including á/ñ/ü
- [ ] Translate on a Capture OCRs first, then translates via the configured LLM
- [ ] Copy image pastes the delimited area into another app as an image
- [ ] Settings downloads tiny and medium, verifies SHA-256, and switching models changes results without reinstall
- [ ] Partial or wrong-region captures are not possible: the delimited rectangle is exactly what gets OCR'd
