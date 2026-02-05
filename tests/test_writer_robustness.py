import os
import tempfile

from zooparse import ZooReader, ZooWriter


def test_writer_robustness_trailing_garbage():
    with tempfile.TemporaryDirectory() as tmpdir:
        path = os.path.join(tmpdir, "robust.zoo")

        # 1. Create a valid file
        with ZooWriter(path, create=True) as writer:
            offset = writer.write({"initial": "data"})
            writer.commit(offset)

        initial_size = os.path.getsize(path)

        # 2. Append a large amount of garbage
        with open(path, "ab") as f:
            f.write(b"G" * 10000)  # 10KB of garbage

        garbage_size = os.path.getsize(path)
        assert garbage_size >= initial_size + 10000

        # 3. Open with Writer (should ignore garbage)
        with ZooWriter(path, create=False) as writer:
            assert writer.transaction_id == 1
            # 4. Write new data (similar size to initial)
            offset = writer.write({"new": "data"})
            writer.commit(offset)

        # 5. Verify file is cleaned (truncated)
        final_size = os.path.getsize(path)

        reader = ZooReader(path)
        assert reader.root == {"new": "data"}
        assert reader.transaction_id == 2
        assert reader.has_trailing_garbage() is False

        # Now final_size should definitely be smaller than garbage_size
        assert final_size < garbage_size
        # And it should be exactly the size of the new data (around 576-640 bytes)
        assert final_size < 1000
