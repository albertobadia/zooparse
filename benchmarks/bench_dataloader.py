import os
import random
import shutil
import time
from pathlib import Path

import zooparse


# Configuration
N_SAMPLES = 5000
SAMPLE_SIZE = 4 * 1024  # 4KB samples
DATA_DIR = Path("benchmark_data")
ZOO_FILE = "benchmark_data.zoo"


def generate_data():
    if DATA_DIR.exists():
        shutil.rmtree(DATA_DIR)
    DATA_DIR.mkdir()

    if os.path.exists(ZOO_FILE):
        os.remove(ZOO_FILE)

    print(f"Generating {N_SAMPLES} samples ({SAMPLE_SIZE} bytes each)...")

    raw_data = [os.urandom(SAMPLE_SIZE) for _ in range(N_SAMPLES)]

    # Traditional ImageFolder-style
    start = time.perf_counter()
    for i, data in enumerate(raw_data):
        with open(DATA_DIR / f"{i}.bin", "wb") as f:
            f.write(data)
    print(f"Write Files time: {time.perf_counter() - start:.2f}s")

    # ZooParse
    start = time.perf_counter()
    zoo = zooparse.open(ZOO_FILE, create=True)
    zoo.root = raw_data
    zoo.commit()
    zoo.close()
    print(f"Write Zoo time: {time.perf_counter() - start:.2f}s")

    return [i for i in range(N_SAMPLES)]


def benchmark_files(indices):
    print("\n--- Traditional: Reading individual files (Random Shuffle) ---")
    start = time.perf_counter()

    bytes_read = 0
    for idx in indices:
        with open(DATA_DIR / f"{idx}.bin", "rb") as f:
            data = f.read()
            bytes_read += len(data)

    duration = time.perf_counter() - start
    ops_sec = N_SAMPLES / duration
    print(f"Time: {duration:.4f}s | Speed: {ops_sec:.2f} items/sec")
    return ops_sec


def benchmark_zoo(indices):
    print("\n--- ZooParse: Reading from single file (Random Shuffle) ---")

    zoo = zooparse.open(ZOO_FILE)
    root = zoo.root

    start = time.perf_counter()

    bytes_read = 0
    for idx in indices:
        data = root[idx]
        bytes_read += len(data)

    duration = time.perf_counter() - start
    ops_sec = N_SAMPLES / duration
    print(f"Time: {duration:.4f}s | Speed: {ops_sec:.2f} items/sec")
    return ops_sec


def run_comparison():
    try:
        indices = generate_data()
        random.shuffle(indices)

        # OS cache might favor files if run first
        file_speed = benchmark_files(indices)
        zoo_speed = benchmark_zoo(indices)

        speedup = zoo_speed / file_speed
        print(f"\nZooParse is {speedup:.2f}x faster than traditional file access.")

    finally:
        if DATA_DIR.exists():
            shutil.rmtree(DATA_DIR)
        if os.path.exists(ZOO_FILE):
            os.remove(ZOO_FILE)


if __name__ == "__main__":
    run_comparison()
