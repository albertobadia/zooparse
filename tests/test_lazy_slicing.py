import os

import zooparse


def test_lazy_slicing():
    path = "test_lazy.zoo"
    # Create a simple zoo file with an array
    if os.path.exists(path):
        os.remove(path)

    with zooparse.ZooWriter(path) as writer:
        # Array of 1000 items (will be a BigList by default in Python bindings)
        root_off = writer.write([i for i in range(1000)])
        writer.commit(root_off)

    reader = zooparse.ZooReader(path)
    arr = reader.root

    print(f"Root type: {type(arr)}")

    # Test slicing
    s = arr[100:200]
    print(f"Slice type: {type(s)}")
    print(f"Slice repr: {s}")

    assert len(s) == 100
    assert s[0] == 100
    assert s[99] == 199

    # Test step
    s2 = arr[100:200:2]
    print(f"Step slice type: {type(s2)}")
    print(f"Step slice repr: {s2}")
    assert len(s2) == 50
    assert s2[0] == 100
    assert s2[1] == 102
    assert s2[49] == 198

    # Test iteration
    items = list(s2)
    assert len(items) == 50
    assert items[0] == 100
    assert items[-1] == 198

    # Test negative step
    s3 = arr[200:100:-1]
    print(f"Negative step slice repr: {s3}")
    assert len(s3) == 100
    assert s3[0] == 200
    assert s3[99] == 101

    print("Lazy slicing tests passed!")


if __name__ == "__main__":
    test_lazy_slicing()
