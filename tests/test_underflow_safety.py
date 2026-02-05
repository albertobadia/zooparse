import os
import tempfile

import pytest

from zooparse import ZooReader, ZooWriter


MAGIC = b"ZOO\x01\r\n\0\0"


def test_reader_underflow_safety():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "corrupt_underflow.zoo")

        with open(path, "wb") as f:
            f.write(MAGIC)  # Magic
            f.write(os.urandom(16))  # UUID
            f.write(os.urandom(8))  # Timestamp
            f.write((1).to_bytes(4, "little"))  # Version
            f.write(b"\0" * 28)  # Reserved (total 64)

            # Position 64 starts here
            f.write(b"A" * 6)
            f.write(MAGIC)  # Dangerous magic at offset 70
            # search_start = 64
            # pos in slice = 6
            # footer_offset = 64 + 6 - 56 = 14
            # 14 < 64 (HEADER_SIZE), so it should be ignored.
            f.write(os.urandom(100))

        with pytest.raises(Exception) as excinfo:
            ZooReader(path)

        assert "No valid footer found" in str(excinfo.value)


def test_writer_open_underflow_safety():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "corrupt_writer.zoo")

        with open(path, "wb") as f:
            f.write(MAGIC)  # Magic
            f.write(os.urandom(16))  # UUID
            f.write(os.urandom(8))  # Timestamp
            f.write((1).to_bytes(4, "little"))  # Version
            f.write(b"\0" * 28)  # Reserved

            f.write(b"B" * 10)
            f.write(MAGIC)  # More dangerous magic
            f.write(os.urandom(50))

        with pytest.raises(Exception) as excinfo:
            ZooWriter(path, create=False)

        assert "No valid footer found" in str(excinfo.value)
