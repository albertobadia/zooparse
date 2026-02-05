import multiprocessing as mp
import os
import random
import time

import zooparse


def worker_task(path, indices, results_queue):
    """Tarea de cada trabajador: abre el archivo y lee los índices asignados."""
    try:
        # Importante: Abrir el archivo dentro del proceso worker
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
    """Divide una lista en n trozos aproximadamente iguales."""
    k, m = divmod(len(alist), n)
    return [alist[i * k + min(i, m) : (i + 1) * k + min(i + 1, m)] for i in range(n)]


def generate_indices_pattern(pattern, total_samples, max_index):
    """Genera índices según el patrón especificado."""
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
        raise ValueError(f"Patrón desconocido: {pattern}")


def run_benchmark(path, num_workers, total_samples, max_index, pattern="random"):
    print(f"\n--- Probando con {num_workers} Workers (Patrón: {pattern}) ---")

    # Generar índices según patrón
    indices = generate_indices_pattern(pattern, total_samples, max_index)
    chunks = split_list(indices, num_workers)
    print(f"Patrón de acceso: {pattern}")
    if pattern == "sequential":
        print("⚡ Acceso secuencial (cache-friendly)")
    elif pattern == "chunked":
        print("📦 Acceso semi-secuencial (chunks localizados)")
    else:
        print("🎲 Acceso aleatorio (caso worst-case)")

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
        print(f"Tiempo promedio por worker: {avg_worker:.4f}s")


if __name__ == "__main__":
    PATH = "large_zoo.zoo"
    if not os.path.exists(PATH):
        print(f"Error: {PATH} no encontrado. Ejecuta primero generate_zoo.py")
        exit(1)

    # Obtener el largo del archivo para los índices
    zoo = zooparse.open(PATH)
    MAX_INDEX = len(zoo.root)
    zoo.close()

    TOTAL_SAMPLES = 200_000

    print(f"\n{'=' * 60}")
    print("📊 COMPARACIÓN DE PATRONES DE ACCESO")
    print(f"{'=' * 60}")

    patterns = ["random", "sequential", "chunked"]

    for pattern in patterns:
        print(f"\n{'-' * 40}")
        print(f"Patrón: {pattern.upper()}")
        print(f"{'-' * 40}")

        # Probamos con 1 worker (Basal)
        run_benchmark(PATH, 1, TOTAL_SAMPLES, MAX_INDEX, pattern)

        # Probamos con 4 workers
        run_benchmark(PATH, 4, TOTAL_SAMPLES, MAX_INDEX, pattern)

        # Probamos con el máximo de CPUs
        cpus = mp.cpu_count()
        run_benchmark(PATH, cpus, TOTAL_SAMPLES, MAX_INDEX, pattern)
