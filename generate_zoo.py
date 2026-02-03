import datetime
import os
import random
import time
import uuid

import zooparse

OUTPUT_FILE = "large_zoo.zoo"
CHUNK_SIZE = 10000
FLUSH_INTERVAL_MB = 1000  # Flush every 1GB to avoid excessive memory usage


def generate_user(index):
    user_id = index
    is_active = random.choice([True, False])
    score_u8 = random.randint(0, 255)
    score_i16 = random.randint(-32000, 32000)
    balance_f64 = random.uniform(-10000.0, 100000.0)

    name = f"User_{index}_{uuid.uuid4()}"
    bio = "Lorem ipsum dolor sit amet " * random.randint(1, 5)
    avatar_bytes = os.urandom(16)

    tags = [f"tag_{i}" for i in range(random.randint(0, 5))]
    metadata = {
        "created_at": datetime.datetime.now().isoformat(),
        "login_count": random.randint(0, 1000),
        "preferences": {
            "theme": random.choice(["dark", "light"]),
            "notifications": random.choice([True, False]),
        },
    }

    history_u64 = zooparse.PackedU64(list(range(index, index + 100)))
    metrics_f32 = zooparse.PackedF32([random.random() for _ in range(50)])

    return {
        "id": user_id,
        "is_active": is_active,
        "scores": {
            "u8": score_u8,
            "i16": score_i16,
        },
        "balance": balance_f64,
        "profile": {
            "name": name,
            "bio": bio,
            "avatar": avatar_bytes,
        },
        "tags": tags,
        "metadata": metadata,
        "history": history_u64,
        "metrics": metrics_f32,
        "null_field": None,
    }


def generate_zoo_file():
    target_gb = 0.1
    target_bytes = int(target_gb * 1024 * 1024 * 1024)
    print(f"Starting generation of {OUTPUT_FILE} (Target: {target_gb} GB)")

    if os.path.exists(OUTPUT_FILE):
        os.remove(OUTPUT_FILE)

    zoo = zooparse.open(OUTPUT_FILE, create=True)
    big_list = zooparse.ZooBigList(zoo, page_size=1024)

    user_count = 0
    start_time = time.time()
    last_flush_size = 0

    try:
        while True:
            for _ in range(CHUNK_SIZE):
                user_data = generate_user(user_count)
                big_list.append(user_data)
                user_count += 1

            total_bytes_written = zoo.current_size

            size_mb = total_bytes_written / 1024 / 1024
            if size_mb - last_flush_size >= FLUSH_INTERVAL_MB:
                zoo.flush()
                last_flush_size = size_mb

            if total_bytes_written >= target_bytes:
                break

            elapsed = time.time() - start_time
            if elapsed > 0:
                rate = total_bytes_written / elapsed / 1024 / 1024
                print(
                    f"Users: {user_count}, "
                    f"Size: {total_bytes_written / 1024 / 1024:.2f} MB "
                    f"({rate:.2f} MB/s)"
                )

        print("Committing final tree structure...")
        tx_id = big_list.commit()

        final_size = zoo.current_size / 1024 / 1024
        print(f"Done! Final file size: {final_size:.2f} MB (Tx: {tx_id})")

    except KeyboardInterrupt:
        print("\nInterrupted. Closing writer.")


if __name__ == "__main__":
    generate_zoo_file()
