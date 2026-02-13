import numpy as np

import zooparse


def test_buffer_optimization(tmp_path):
    path = tmp_path / "test_buffer_opt.zoo"

    with zooparse.ZooWriter(str(path)) as writer:
        data = np.arange(100, 200, dtype=np.float64)
        root_off = writer.write_packed_f64(data.tolist())
        writer.commit(root_off)

    reader = zooparse.ZooReader(str(path))
    arr = reader.root

    mv = memoryview(arr)
    np_arr = np.asarray(mv)
    assert np_arr.dtype == np.float64
    assert len(np_arr) == 100
    assert np_arr[0] == 100.0
    assert np_arr[99] == 199.0

    s = arr[10:20]
    assert len(s) == 10
    assert s[0] == 110.0
    assert s[9] == 119.0

    s2 = arr[10:20:2]
    assert len(s2) == 5
    assert s2[0] == 110.0
    assert s2[1] == 112.0
    assert s2[4] == 118.0
