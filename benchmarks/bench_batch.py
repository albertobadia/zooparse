"""Benchmark: individual access vs batch slicing on a large .zoo file.

Compares __getitem__ one-by-one vs slice-based batch retrieval
at different offsets and with random ranges.

Requires a pre-generated large_zoo.zoo (use: uv run python -m benchmarks.generate).
"""

import random

import zooparse
from benchmarks.helpers import (
    BenchmarkResult,
    file_info,
    print_header,
    print_result,
    print_summary,
    require_file,
    timed,
)


FILENAME = "large_zoo.zoo"
BATCH_SIZE = 10_000


def run() -> list[BenchmarkResult]:
    require_file(FILENAME)
    info = file_info(FILENAME)
    results: list[BenchmarkResult] = []

    print_header("Batch Access Benchmark")
    print(f"  File: {info['path']} ({info['size_display']})")

    zoo = zooparse.open(FILENAME)
    root = zoo.root
    list_len = len(root)
    print(f"  List length: {list_len:,}")
    print(f"  Batch size:  {BATCH_SIZE:,}")
    print()

    # --- Individual access (with field reads) ---
    count = min(BATCH_SIZE, list_len)
    with timed() as t:
        for i in range(count):
            entry = root[i]
            _ = entry["id"]
            _ = entry["is_active"]
    r = BenchmarkResult("individual_with_fields", count, t["duration"])
    results.append(r)
    print_result(r)

    # --- Individual access (raw, no field reads) ---
    with timed() as t:
        for i in range(count):
            _ = root[i]
    r = BenchmarkResult("individual_raw", count, t["duration"])
    results.append(r)
    print_result(r)

    # --- Batch slices at various offsets ---
    offsets_to_test = [0]
    quarter = list_len // 4
    half = list_len // 2
    three_quarter = (list_len * 3) // 4
    near_end = max(0, list_len - BATCH_SIZE)

    for off in [quarter, half, three_quarter, near_end]:
        if off not in offsets_to_test and off < list_len:
            offsets_to_test.append(off)

    for off in offsets_to_test:
        end = min(off + BATCH_SIZE, list_len)
        actual = end - off
        if actual <= 0:
            continue

        with timed() as t:
            batch = root[off:end]
            for entry in batch:
                _ = entry["id"]
                _ = entry["is_active"]
        r = BenchmarkResult(
            f"batch[{off}:{end}]_with_fields",
            len(batch),
            t["duration"],
        )
        results.append(r)
        print_result(r)

    # --- Batch slice raw (no field access) ---
    with timed() as t:
        batch = root[0:BATCH_SIZE]
    r = BenchmarkResult(
        f"batch[0:{BATCH_SIZE}]_raw",
        len(batch),
        t["duration"],
        extra={"note": "slice only, no field access"},
    )
    results.append(r)
    print_result(r)

    # --- Random slices ---
    random.seed(42)
    num_slices = 10
    slice_ranges = []
    for _ in range(num_slices):
        a = random.randint(0, max(0, list_len - BATCH_SIZE))
        b = min(a + BATCH_SIZE, list_len)
        slice_ranges.append((a, b))

    total_items = 0
    with timed() as t:
        for start_idx, end_idx in slice_ranges:
            batch = root[start_idx:end_idx]
            for entry in batch:
                total_items += 1
                _ = entry["id"]
                _ = entry["is_active"]
    r = BenchmarkResult(
        f"{num_slices}_random_batches",
        total_items,
        t["duration"],
    )
    results.append(r)
    print_result(r)

    print_summary(results)
    return results


if __name__ == "__main__":
    run()
