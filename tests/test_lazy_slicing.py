import zooparse


def test_lazy_slicing(tmp_path):
    path = tmp_path / "test_lazy.zoo"

    with zooparse.ZooWriter(str(path)) as writer:
        root_off = writer.write([i for i in range(1000)])
        writer.commit(root_off)

    reader = zooparse.ZooReader(str(path))
    arr = reader.root

    s = arr[100:200]
    assert len(s) == 100
    assert s[0] == 100
    assert s[99] == 199

    s2 = arr[100:200:2]
    assert len(s2) == 50
    assert s2[0] == 100
    assert s2[1] == 102
    assert s2[49] == 198

    items = list(s2)
    assert len(items) == 50
    assert items[0] == 100
    assert items[-1] == 198

    s3 = arr[200:100:-1]
    assert len(s3) == 100
    assert s3[0] == 200
    assert s3[99] == 101
