#!/usr/bin/env python3
"""Reproducible head-to-head benchmarks: upstream `ftfy` v6.3.1 vs compiled `ftfy-rs`.

Every benchmark asserts exact output equality (`rs_out == py_out`) before timing.
Run via:

    .venv/bin/python benchmarks/bench.py
"""

from __future__ import annotations

import gc
import platform
import statistics
import sys
import time
import tracemalloc
from typing import Any, Callable, List, Tuple

import ftfy
import ftfy_rs


def build_clean_ascii_corpus(target_kb: int = 100) -> str:
    paragraph = (
        "Distributed retrieval pipelines ingest millions of scraped web articles, "
        "release notes, financial filings, and documentation pages every hour. "
        "Most documents are already clean ASCII or valid UTF-8, yet cleaning stages "
        "must still scan every line to catch occasional encoding corruption.\n"
    )
    repeats = max(1, (target_kb * 1024) // len(paragraph.encode("utf-8")))
    return paragraph * repeats


def build_clean_utf8_corpus(target_kb: int = 100) -> str:
    paragraph = (
        "Résumé de l'étude à Montréal: naïve façade, café crème, über den Wolken.\n"
        "日本語のテキスト処理と韓国語のハングル (ちゃぶ台返し / 입니다) を含む文書。\n"
        "Привет мир — Ελληνικά — العربية — status check ✔ deployed cleanly.\n"
    )
    repeats = max(1, (target_kb * 1024) // len(paragraph.encode("utf-8")))
    return paragraph * repeats


def build_rag_mojibake_doc(target_kb: int = 50) -> str:
    block = (
        "âœ” Release summary &mdash; CafÃ© rÃ©sumÃ© &amp; naÃ¯ve faÃ§ade\r\n"
        "â€œWe shipped v2.4,â€ said P&EACUTE;REZ: \x1b[32mPASS\x1b[0m (100&euro;).\r\n"
        "Typography glitch: ﬂuﬃeﬆ ＬＯＵＤ　ＮＯＩＳＥＳ and voilÃ le travail.\r\n"
        "Standard clean English line with no corruption at all in this paragraph.\n"
        "Another clean line describing API latency, cache hit rates, and metrics.\n"
        "Mixed inline mojibake: it&#x2019;s â€œgreatâ€ when encoding stays UTF-8.\n"
    )
    repeats = max(1, (target_kb * 1024) // len(block.encode("utf-8")))
    return block * repeats


def build_heavy_multilayer_mojibake(target_kb: int = 50) -> str:
    clean_lines = [
        "Café résumé naïve façade — “quoted text” & ‘apostrophe’ ✔",
        "Voilà le travail! À la mode, über alles, señor & élève.",
        "Привет мир — русский текст в кодировке UTF-8",
        "日本語のテスト文字列と記号 — 100€ • £50 • ¥200",
    ]
    corrupted: List[str] = []
    # Double UTF-8 -> Latin-1 -> sloppy-windows-1252
    for line in clean_lines:
        m1 = line.encode("utf-8").decode("latin-1")
        m2 = m1.encode("utf-8").decode("sloppy-windows-1252")
        corrupted.append(m2)
    # MacRoman mojibake
    corrupted.append("“MacRoman quotes” — café © 2026".encode("utf-8").decode("macroman"))
    # Lossy replacement & space-for-A0
    corrupted.append("â€œ like this â€\ufffd and voilÃ le travail")
    block = "\n".join(corrupted) + "\n"
    repeats = max(1, (target_kb * 1024) // len(block.encode("utf-8")))
    return block * repeats


def build_rag_batch(n_docs: int = 2000) -> List[str]:
    clean_ascii = (
        "API Gateway latency p99 stayed at 14.2ms across 12 availability zones. "
        "Zero dropped connections were recorded during the rolling deployment."
    )
    clean_utf8 = (
        "Équipe d'ingénierie à Paris et 東京: résumé technique validé sans erreur."
    )
    dirty_web = (
        "âœ” CafÃ© rÃ©sumÃ© &mdash; â€œquotedâ€ P&EACUTE;REZ "
        "\x1b[36mINFO\x1b[0m ﬂuﬃeﬆ ＬＯＵＤ　ＮＯＩＳＥＳ\r\n"
    )
    dirty_double = "CafÃƒÂ© rÃƒÂ©sumÃƒÂ© naÃƒÂ¯ve â€œtestâ€ voilÃ le travail"

    docs: List[str] = []
    for i in range(n_docs):
        r = i % 10
        if r < 6:
            docs.append(f"[doc-{i}] {clean_ascii}")
        elif r < 8:
            docs.append(f"[doc-{i}] {clean_utf8}")
        elif r == 8:
            docs.append(f"[doc-{i}] {dirty_web}")
        else:
            docs.append(f"[doc-{i}] {dirty_double}")
    return docs


def time_fn(fn: Callable[[], Any], warmup: int = 3, repeats: int = 11) -> float:
    for _ in range(warmup):
        fn()
    samples: List[float] = []
    for _ in range(repeats):
        t0 = time.perf_counter()
        fn()
        samples.append((time.perf_counter() - t0) * 1000.0)
    return statistics.median(samples)


def measure_peak_kib(fn: Callable[[], Any]) -> float:
    gc.collect()
    tracemalloc.start()
    fn()
    _, peak = tracemalloc.get_traced_memory()
    tracemalloc.stop()
    return peak / 1024.0


def main() -> None:
    print(
        f"Environment: {platform.system()} {platform.machine()}, "
        f"Python {platform.python_version()}, "
        f"ftfy {ftfy.__version__} vs ftfy-rs {ftfy_rs.__version__}"
    )
    print()

    clean_ascii_100k = build_clean_ascii_corpus(100)
    clean_utf8_100k = build_clean_utf8_corpus(100)
    rag_50k = build_rag_mojibake_doc(50)
    rag_500k = build_rag_mojibake_doc(500)
    heavy_50k = build_heavy_multilayer_mojibake(50)
    batch_2k = build_rag_batch(2000)

    workloads: List[Tuple[str, str, Callable[[], Any], Callable[[], Any]]] = [
        (
            "Clean ASCII corpus (fast path)",
            f"{len(clean_ascii_100k.encode('utf-8')) / 1024:.1f} KB",
            lambda: ftfy.fix_text(clean_ascii_100k),
            lambda: ftfy_rs.fix_text(clean_ascii_100k),
        ),
        (
            "Clean multilingual UTF-8 corpus",
            f"{len(clean_utf8_100k.encode('utf-8')) / 1024:.1f} KB",
            lambda: ftfy.fix_text(clean_utf8_100k),
            lambda: ftfy_rs.fix_text(clean_utf8_100k),
        ),
        (
            "Mojibake web/RAG document (50 KB)",
            f"{len(rag_50k.encode('utf-8')) / 1024:.1f} KB",
            lambda: ftfy.fix_text(rag_50k),
            lambda: ftfy_rs.fix_text(rag_50k),
        ),
        (
            "Mojibake web/RAG document (500 KB)",
            f"{len(rag_500k.encode('utf-8')) / 1024:.1f} KB",
            lambda: ftfy.fix_text(rag_500k),
            lambda: ftfy_rs.fix_text(rag_500k),
        ),
        (
            "Heavily corrupted multi-layer mojibake",
            f"{len(heavy_50k.encode('utf-8')) / 1024:.1f} KB",
            lambda: ftfy.fix_text(heavy_50k),
            lambda: ftfy_rs.fix_text(heavy_50k),
        ),
        (
            "Batch 2,000 mixed RAG docs (loop vs fix_text_batch)",
            f"{sum(len(d.encode('utf-8')) for d in batch_2k) / 1024:.1f} KB",
            lambda: [ftfy.fix_text(d) for d in batch_2k],
            lambda: ftfy_rs.fix_text_batch(batch_2k),
        ),
        (
            "Batch 2,000 mixed RAG docs (loop vs fix_text)",
            f"{sum(len(d.encode('utf-8')) for d in batch_2k) / 1024:.1f} KB",
            lambda: [ftfy.fix_text(d) for d in batch_2k],
            lambda: [ftfy_rs.fix_text(d) for d in batch_2k],
        ),
    ]

    print("=== Speed (median latency, lower is better) ===")
    print(f"{'Workload':<52} {'Size':>8} {'ftfy (Py)':>11} {'ftfy-rs':>11} {'Speedup':>9}")
    print("-" * 96)

    for label, size_str, py_fn, rs_fn in workloads:
        py_out = py_fn()
        rs_out = rs_fn()
        assert rs_out == py_out, f"Output mismatch on {label}!"

        py_ms = time_fn(py_fn, warmup=2, repeats=9)
        rs_ms = time_fn(rs_fn, warmup=2, repeats=9)
        speedup = py_ms / rs_ms if rs_ms > 0 else float("inf")
        print(f"{label:<52} {size_str:>8} {py_ms:>8.2f} ms {rs_ms:>8.2f} ms {speedup:>8.1f}x")

    print()
    print("=== Peak Python Heap Memory (tracemalloc, lower is better) ===")
    print(f"{'Workload':<52} {'ftfy (Py)':>12} {'ftfy-rs':>12} {'Reduction':>10}")
    print("-" * 90)
    for label, _size_str, py_fn, rs_fn in workloads[:6]:
        py_kib = measure_peak_kib(py_fn)
        rs_kib = measure_peak_kib(rs_fn)
        ratio = py_kib / rs_kib if rs_kib > 0.01 else float("inf")
        ratio_str = f"{ratio:.1f}x" if ratio < 10000 else ">1000x"
        print(f"{label:<52} {py_kib:>9.1f} KiB {rs_kib:>9.1f} KiB {ratio_str:>10}")


if __name__ == "__main__":
    main()
