import pathlib

import zooparse

current_dir = pathlib.Path(__file__).parent.absolute()
input_path = str(current_dir / "sample_data/large_zoo.zoo")

zoo = zooparse.open(input_path)

print(zoo.root[204000].to_python())

count = 0

for i in zoo.root:
    print(i.to_python())
    count += 1
    if count == 1000:
        break
