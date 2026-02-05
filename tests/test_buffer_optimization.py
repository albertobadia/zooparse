import os

import numpy as np

import zooparse


def test_buffer_optimization():
    path = "test_buffer_opt.zoo"
    if os.path.exists(path):
        os.remove(path)

    # Create a zoo file with a packed array
    with zooparse.ZooWriter(path) as writer:
        # Packed array of float64
        data = np.arange(100, 200, dtype=np.float64)
        root_off = writer.write_packed_f64(data.tolist())
        writer.commit(root_off)

    reader = zooparse.ZooReader(path)
    arr = reader.root

    print("Testing buffer protocol on PyValueRef (PackedF64)...")
    mv = memoryview(arr)
    np_arr = np.asarray(mv)
    assert np_arr.dtype == np.float64
    assert len(np_arr) == 100
    assert np_arr[0] == 100.0
    assert np_arr[99] == 199.0
    print("PyValueRef buffer protocol OK!")

    print("Testing buffer protocol on PyZooSlice (Contiguous)...")
    s = arr[10:20]
    mv_s = memoryview(s)
    np_s = np.asarray(mv_s)
    assert len(np_s) == 10
    assert np_s[0] == 110.0
    assert np_s[9] == 119.0
    print("PyZooSlice contiguous buffer OK!")

    print("Testing buffer protocol on PyZooSlice (Stepped)...")
    s2 = arr[10:20:2]
    mv_s2 = memoryview(s2)
    np_s2 = np.asarray(mv_s2)
    assert len(np_s2) == 5
    assert np_s2[0] == 110.0
    assert np_s2[1] == 112.0
    assert np_s2[4] == 118.0
    print("PyZooSlice stepped buffer OK!")

    print("Checking if memory is released correctly (manual check)...")
    del mv
    del mv_s
    del mv_s2

    print("Buffer optimization tests passed!")


if __name__ == "__main__":
    test_buffer_optimization()
