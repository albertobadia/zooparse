import multiprocessing as mp
import os
import random
import time

import zooparse


def worker_task(path, indices, results_queue):
    """Worker task: opens the file and reads the assigned indices."""
    try:
        # Important: Open the file inside the worker process
        zoo = zooparse.open(path)
        root = zoo.root

        count = 0
        start_time = time.perf_counter()

        for idx in indices:
            _ = root[idx]
            count += 1

        end_time = time.perf_counter()
        results_queue.put((count, end_time - start_time))
    except Exception as e:
        results_queue.put(e)


def split_list(alist, n):
    """Splits a list into n approximately equal chunks."""
    k, m = divmod(len(alist), n)
    return [alist[i * k + min(i, m) : (i + 1) * k + min(i + 1, m)] for i in range(n)]


def generate_indices_pattern(pattern, total_samples, max_index):
    """Generates indices according to the specified pattern."""
    if pattern == "random":
        return [random.randint(0, max_index - 1) for _ in range(total_samples)]
    elif pattern == "sequential":
        return list(range(total_samples))
    elif pattern == "chunked":
        chunk_size = max(1000, total_samples // 10)
        indices = []
        for start in range(0, total_samples, chunk_size):
            chunk = list(range(start, min(start + chunk_size, total_samples)))
            random.shuffle(chunk)
            indices.extend(chunk)
        return indices
    else:
        raise ValueError(f"Unknown pattern: {pattern}")


def run_benchmark(path, num_workers, total_samples, max_index, pattern="random"):
    print(f"\n--- Testing with {num_workers} Workers (Pattern: {pattern}) ---")

    # Generate indices based on pattern
    indices = generate_indices_pattern(pattern, total_samples, max_index)
    chunks = split_list(indices, num_workers)
    print(f"Access pattern: {pattern}")
    if pattern == "sequential":
        print("⚡ Sequential access (cache-friendly)")
    elif pattern == "chunked":
        print("📦 Semi-sequential access (localized chunks)")
    else:
        print("🎲 Random access (worst-case)")

    results_queue = mp.Queue()
    processes = []

    start_total = time.perf_counter()

    for i in range(num_workers):
        p = mp.Process(target=worker_task, args=(path, chunks[i], results_queue))
        processes.append(p)
        p.start()

    total_count = 0
    worker_times = []

    for _ in range(num_workers):
        res = results_queue.get()
        if isinstance(res, Exception):
            raise res
        count, duration = res
        total_count += count
        worker_times.append(duration)

    for p in processes:
        p.join()

    end_total = time.perf_counter()
    total_duration = end_total - start_total

    avg_speed = total_count / total_duration
    print(f"Total leídos: {total_count}")
    print(f"Tiempo Total: {total_duration:.4f}s")
    print(f"Velocidad Agregada: {avg_speed:,.2f} items/sec")
    if worker_times:
        avg_worker = sum(worker_times) / len(worker_times)
        print(f"Average time per worker: {avg_worker:.4f}s")


if __name__ == "__main__":
    PATH = "examples/sample_data/large_zoo.zoo"
    if not os.path.exists(PATH):
        print(f"Error: {PATH} not found. Run generate_zoo.py first")
        exit(1)

    # Get file length for indices
    zoo = zooparse.open(PATH)
    MAX_INDEX = len(zoo.root)
    zoo.close()

    TOTAL_SAMPLES = 200_000

    print(f"\n{'=' * 60}")
    print("📊 ACCESS PATTERN COMPARISON")
    print(f"{'=' * 60}")

    patterns = ["random", "sequential", "chunked"]

    for pattern in patterns:
        print(f"\n{'-' * 40}")
        print(f"Pattern: {pattern.upper()}")
        print(f"{'-' * 40}")

        # Test with 1 worker (Baseline)
        run_benchmark(PATH, 1, TOTAL_SAMPLES, MAX_INDEX, pattern)

        # Test with 4 workers
        run_benchmark(PATH, 4, TOTAL_SAMPLES, MAX_INDEX, pattern)

        # Test with max CPUs
        cpus = mp.cpu_count()
        run_benchmark(PATH, cpus, TOTAL_SAMPLES, MAX_INDEX, pattern)
