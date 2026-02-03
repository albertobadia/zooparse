"""
Example 01: Hello World - Basic file creation and reading

This is the simplest possible example of ZooParse.
"""

from zooparse import ZooReader, ZooWriter

path = "hello.zoo"

writer = ZooWriter(path)
offset = writer.write({"message": "Hello, World!"})
writer.commit(offset)

reader = ZooReader(path)
print(reader.root)
