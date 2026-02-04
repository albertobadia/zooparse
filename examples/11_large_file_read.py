import pathlib

import zooparse


current_dir = pathlib.Path(__file__).parent.absolute()
input_path = str(current_dir / "sample_data/large_zoo.zoo")

zoo = zooparse.open(input_path)

print(zoo.root[404000].native)

for i in zoo.root[:100]:
    print(i.native)
