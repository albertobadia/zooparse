"""
Example 01: Hello World - Basic file creation and reading

This is the simplest possible example of ZooParse.
"""

import zooparse


path = "hello.zoo"

with zooparse.open(path) as zoo:
    zoo.root = {"message": "Hello, World!"}

zoo = zooparse.open(path)
print(zoo.root)
