import hashlib
import os

import zooparse


def run_image_demo():
    filename = "images.zoo"
    if os.path.exists(filename):
        os.remove(filename)

    print("Creating image storage demo...")

    # 1. Create fake "images" (random bytes)
    # A 4K image (3840x2160x3 bytes) is ~24MB. Let's do a smaller one for demo speed.
    # 64KB random buffer
    image_data_1 = os.urandom(64 * 1024)
    image_hash_1 = hashlib.sha256(image_data_1).hexdigest()

    print(f"Generated Image 1 (64KB), Hash: {image_hash_1}")

    # 2. Store in ZooParse
    with zooparse.open(filename, create=True) as zoo:
        # We can store raw bytes directly
        dataset = [
            {"id": 1, "name": "image_001.raw", "data": image_data_1},
            {"id": 2, "name": "image_002.raw", "data": b"\xde\xad\xbe\xef" * 1024},
        ]

        # Write list to root
        zoo.root = dataset
        print(f"Stored {len(dataset)} images in {filename}")

    # 3. Read back and verify
    print("Reading back...")
    reader = zooparse.open(filename)
    root = reader.root

    loaded_img_1 = root[0]["data"]

    # Verify type
    if isinstance(loaded_img_1, bytes):
        print("Success: Loaded data IS bytes (binary).")
    else:
        print(f"Error: Loaded data is {type(loaded_img_1)}")

    # Verify content
    loaded_hash = hashlib.sha256(loaded_img_1).hexdigest()
    print(f"Loaded Image 1 Hash: {loaded_hash}")

    if image_hash_1 == loaded_hash:
        print("✅ VERIFICATION PASSED: Data integrity maintained.")
    else:
        print("❌ VERIFICATION FAILED: Data corruption detected.")

    print(f"Accessing metadata: {root[0]['name']}")


if __name__ == "__main__":
    run_image_demo()
