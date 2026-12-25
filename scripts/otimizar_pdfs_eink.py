#!/usr/bin/env python3
"""
Otimizador de PDFs para telas E-Ink Carta (Kindle Paperwhite 4 — 1072x1448, 16 tons de cinza).
Converte imagens RGB embutidas para escala de cinza nativa preservando texto vetorial e integridade.

Uso:
    python otimizar_pdfs_eink.py /caminho/para/documents
"""

import io
import os
import shutil
import sys
import tempfile
import time
import pymupdf
from PIL import Image, ImageOps


def otimizar_pdf(path: str, tmp_dir: str, max_w: int = 1072, max_h: int = 1448, jpeg_q: int = 75):
    t0 = time.time()
    nome = os.path.basename(path)
    orig_size = os.path.getsize(path)
    src_local = os.path.join(tmp_dir, "src_" + nome)
    out_local = os.path.join(tmp_dir, "opt_" + nome)
    shutil.copy2(path, src_local)

    doc = pymupdf.open(src_local)
    n_pages = len(doc)
    orig_text_sample = sum(len(doc[i].get_text("text")) for i in range(min(20, n_pages)))

    seen = set()
    replaced = 0
    skipped = 0

    for pno in range(n_pages):
        page = doc[pno]
        for im in page.get_images(full=True):
            xref, smask = im[0], im[1]
            if xref in seen:
                continue
            seen.add(xref)
            if smask != 0:
                skipped += 1
                continue
            try:
                info = doc.extract_image(xref)
                if not info or not info.get("image"):
                    skipped += 1
                    continue
                raw = info["image"]
                if len(raw) < 2048:
                    skipped += 1
                    continue
                pil_img = Image.open(io.BytesIO(raw))
                if pil_img.mode not in ("L", "1"):
                    pil_img = ImageOps.grayscale(pil_img)
                w, h = pil_img.size
                if w > max_w or h > max_h:
                    pil_img.thumbnail((max_w, max_h), Image.Resampling.LANCZOS)

                buf_jpg = io.BytesIO()
                pil_img.convert("L").save(buf_jpg, format="JPEG", quality=jpeg_q, optimize=True)
                best = buf_jpg.getvalue()

                if pil_img.mode == "1" or (w * h <= 1600 * 1600):
                    q4 = pil_img.convert("L").point(lambda v: (v // 17) * 17)
                    buf_png = io.BytesIO()
                    q4.save(buf_png, format="PNG", optimize=True, compress_level=9)
                    if len(buf_png.getvalue()) < len(best):
                        best = buf_png.getvalue()

                was_color = info.get("colorspace", 1) >= 3
                if len(best) < len(raw) or (was_color and len(best) <= int(len(raw) * 1.05)):
                    page.replace_image(xref, stream=best)
                    replaced += 1
                else:
                    skipped += 1
            except Exception:
                skipped += 1

    doc.save(out_local, garbage=4, deflate=True, deflate_images=True, deflate_fonts=True, clean=True)
    doc.close()

    # Validacao obrigatoria de integridade antes de substituir o arquivo
    vdoc = pymupdf.open(out_local)
    v_pages = len(vdoc)
    v_text_sample = sum(len(vdoc[i].get_text("text")) for i in range(min(20, v_pages)))
    vdoc.close()

    new_size = os.path.getsize(out_local)
    dt = time.time() - t0

    if v_pages != n_pages or (orig_text_sample > 0 and v_text_sample < int(orig_text_sample * 0.95)):
        print(f"[ABORTADO] {nome}: integridade divergente")
        return (orig_size, orig_size)

    if new_size < orig_size:
        tmp_dst = path + ".opt_tmp"
        shutil.copy2(out_local, tmp_dst)
        os.replace(tmp_dst, path)
        ganho = (1.0 - (new_size / orig_size)) * 100.0
        print(f"[OK] {nome}: {orig_size/1048576:.2f} -> {new_size/1048576:.2f} MB (-{ganho:.1f}%) | imgs={replaced} | {dt:.1f}s")
        return (orig_size, new_size)

    print(f"[MANTIDO] {nome}: ja otimizado ({orig_size/1048576:.2f} MB)")
    return (orig_size, orig_size)


def main():
    if len(sys.argv) < 2 or not os.path.isdir(sys.argv[1]):
        print("Uso: python otimizar_pdfs_eink.py <diretorio_de_pdfs>")
        sys.exit(1)
    alvo = sys.argv[1]
    with tempfile.TemporaryDirectory(prefix="eink_pdf_") as tmp_dir:
        tot_a = tot_d = 0
        for nome in sorted(os.listdir(alvo)):
            if nome.lower().endswith(".pdf"):
                a, d = otimizar_pdf(os.path.join(alvo, nome), tmp_dir)
                tot_a += a
                tot_d += d
        if tot_a > 0:
            pct = (1.0 - tot_d / tot_a) * 100.0
            print(f"TOTAL: {tot_a/1048576:.2f} MB -> {tot_d/1048576:.2f} MB (-{pct:.1f}%)")


if __name__ == "__main__":
    main()
