import os

import zooparse


FILE = "diag.zoo"
if os.path.exists(FILE):
    os.remove(FILE)

try:
    with zooparse.open(FILE) as zoo:
        bl = zooparse.ZooBigList(zoo, page_size=10)
        bl.append(1)
        bl.commit()

    with zooparse.open(FILE) as zoo:
        root = zoo.root
        print(f"Root offset: {root.offset()}")
        print(f"Is biglist: {root.is_biglist()}")
        print(f"Repr: {repr(root)}")
        print(f"Str: {root}")
        try:
            print(f"To python: {root.to_python()}")
        except Exception as e:
            print(f"to_python error: {type(e).__name__}: {e}")

except Exception as e:
    print(f"Error: {e}")
finally:
    if os.path.exists(FILE):
        os.remove(FILE)
