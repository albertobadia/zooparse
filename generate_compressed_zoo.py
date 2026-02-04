import datetime
import os
import random
import time

import zooparse

OUTPUT_FILE = "compressed_zoo.zoo"
CHUNK_SIZE = 5000
TARGET_GB = 10  # Targeted raw size
FLUSH_INTERVAL_MB = 250

# Highly repetitive text templates for better compression
BIO_TEMPLATES = [
    "User {name} joined the platform on {date}. "
    "Interested in {hobby1}, {hobby2}, and {hobby3}. " * 10,
    "Expert in {skill1} and {skill2}. Contributing to {project} since {year}. " * 10,
    "Loves {tag1}, {tag2}, {tag3}. Working as a {job} in {city}. " * 10,
]


def generate_user(index, zoo):
    user_id = index
    is_active = random.choice([True, False])

    # Repetitive bio text
    name = f"User_{index}"
    bio_text = BIO_TEMPLATES[index % len(BIO_TEMPLATES)].format(
        name=name,
        date="2024-01-01",
        hobby1="coding",
        hobby2="Rust",
        hobby3="Python",
        skill1="performance",
        skill2="databases",
        project="zooparse",
        year="2023",
        tag1="storage",
        tag2="efficiency",
        tag3="speed",
        job="Engineer",
        city="TechCity",
    )

    # Large binary with patterns
    # 2KB of data with many repeated bytes (highly compressible)
    pattern = os.urandom(64)
    avatar_bytes = pattern * 32

    # Structured logs (repetitive prefixes)
    logs = [
        f"[INFO] {datetime.datetime.now().isoformat()} - "
        f"Performance metric: {random.random()}"
        for _ in range(10)
    ]
    log_blob = "\n".join(logs)

    tags = [f"tag_{i}" for i in range(5)]

    # We use zoo.compress on fields > 1024 bytes (default min_size)
    # bio_text is around 500-800 bytes depending on template, let's force compression
    # by lowering min_size or just making it longer.

    return {
        "id": user_id,
        "is_active": is_active,
        "profile": {
            "name": name,
            "bio": zoo.compress(
                bio_text, min_size=100
            ),  # Explicitly compress even smaller text
            "avatar": zoo.compress(avatar_bytes),  # Large binary
        },
        "system": {
            "logs": zoo.compress(log_blob, min_size=200),
            "config": {"debug": True, "version": "1.0.0"},
        },
        "tags": tags,
        "metadata": {
            "created_at": datetime.datetime.now().isoformat(),
            "last_login": datetime.datetime.now().isoformat(),
        },
    }


def generate_zoo_file():
    target_bytes = int(TARGET_GB * 1024 * 1024 * 1024)
    print(f"Starting generation of {OUTPUT_FILE} (Target roughly: {TARGET_GB} GB raw)")

    if os.path.exists(OUTPUT_FILE):
        os.remove(OUTPUT_FILE)

    with zooparse.open(OUTPUT_FILE, create=True) as zoo:
        big_list = zooparse.ZooBigList(zoo, page_size=1024)

        user_count = 0
        start_time = time.time()
        last_flush_size = 0

        try:
            while True:
                for _ in range(CHUNK_SIZE):
                    user_data = generate_user(user_count, zoo)
                    big_list.append(user_data)
                    user_count += 1

                total_bytes_written = zoo.current_size
                size_mb = total_bytes_written / 1024 / 1024

                if size_mb - last_flush_size >= FLUSH_INTERVAL_MB:
                    zoo.flush()
                    last_flush_size = size_mb

                elapsed = time.time() - start_time
                if elapsed > 0:
                    rate = total_bytes_written / elapsed / 1024 / 1024
                    print(
                        f"Users: {user_count}, "
                        f"Compressed Size: {size_mb:.2f} MB "
                        f"({rate:.2f} MB/s)"
                    )

                # Stop when we reached the real size target
                if total_bytes_written >= target_bytes:
                    break

            print("Committing structure...")
            big_list.commit()

            final_size = zoo.current_size / 1024 / 1024
            # Approximate raw size: each user has ~3KB bio + 2KB avatar
            # + logs + metadata
            # Estimated raw size per user: ~6KB
            # 50,000 * 6KB = 300MB

            print(f"Done! Final compressed file size: {final_size:.2f} MB")
            print(f"Total Users: {user_count}")

        except KeyboardInterrupt:
            print("\nInterrupted.")


if __name__ == "__main__":
    generate_zoo_file()
