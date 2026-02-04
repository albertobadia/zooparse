import os

import zooparse


# Implementation of a PyTorch-like Dataset using ZooParse as backend.


class ZooDataset:
    """
    Dataset following the PyTorch protocol using ZooParse.
    """

    def __init__(self, zoo_path):
        self.zoo_path = zoo_path
        # mmap-based access ensures minimal RAM footprint.
        self.zoo = zooparse.open(zoo_path)
        self.data = self.zoo.root

    def __len__(self):
        return len(self.data)

    def __getitem__(self, idx):
        # O(log N) access via B-Tree traversal.
        item = self.data[idx]

        # Transformation logic (e.g., bytes to Tensor) would go here.
        image_bytes = item["data"]
        label = item["label"]

        return image_bytes, label


def example_usage():
    path = "ai_train.zoo"
    with zooparse.open(path, create=True) as zoo:
        zoo.root = [
            {"data": b"fakedata_img1", "label": 0},
            {"data": b"fakedata_img2", "label": 1},
            {"data": b"fakedata_img3", "label": 0},
        ]

    dataset = ZooDataset(path)
    print(f"Dataset loaded with {len(dataset)} samples.")

    # Random access demo
    img, target = dataset[1]
    print(f"Sample 1 -> Label: {target}, Data: {img}")

    print("\nBENEFITS FOR AI:")
    print("- Global Shuffling: Efficient random.shuffle(indices).")
    print("- Multi-Worker Support: Concurrent mmap access.")
    print("- Low RAM: Only active items are loaded into memory.")


if __name__ == "__main__":
    example_usage()
    if os.path.exists("ai_train.zoo"):
        os.remove("ai_train.zoo")
