import os

import pytest

from zooparse import ZooReader, ZooWriter


MAGIC = b"ZOO\x01\r\n\0\0"


def test_reader_underflow_safety(tmp_path):
    path = str(tmp_path / "corrupt_underflow.zoo")

    with open(path, "wb") as f:
        f.write(MAGIC)
        f.write(os.urandom(16))
        f.write(os.urandom(8))
        f.write((1).to_bytes(4, "little"))
        f.write(b"\0" * 28)

        f.write(b"A" * 6)
        f.write(MAGIC)
        f.write(os.urandom(100))

    with pytest.raises(Exception) as excinfo:
        ZooReader(path)

    assert "No valid footer found" in str(excinfo.value)


def test_writer_open_underflow_safety(tmp_path):
    path = str(tmp_path / "corrupt_writer.zoo")

    with open(path, "wb") as f:
        f.write(MAGIC)
        f.write(os.urandom(16))
        f.write(os.urandom(8))
        f.write((1).to_bytes(4, "little"))
        f.write(b"\0" * 28)

        f.write(b"B" * 10)
        f.write(MAGIC)
        f.write(os.urandom(50))

    with pytest.raises(Exception) as excinfo:
        ZooWriter(path, create=False)

    assert "No valid footer found" in str(excinfo.value)
