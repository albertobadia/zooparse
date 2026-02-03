def test_version():
    from zooparse import get_version

    version = get_version()
    assert version == "0.1.0"
