from zooparse import ZooBigList, ZooParse


def test_portability(tmp_path):
    file_path = tmp_path / "portability_test.zoo"

    print("--- Creando ZooBigList con page_size=10 ---")
    with ZooParse(str(file_path)) as zoo:
        bl = ZooBigList(zoo, page_size=10)
        for i in range(101):
            bl.append(f"item_{i}")
        bl.commit()

    print("\n--- Reabriendo con page_size por defecto (1000) ---")
    with ZooParse(str(file_path)) as zoo:
        bl = zoo.root
        print(f"Objeto raíz: {bl}")

        print(f"Tipo de objeto raíz: {type(bl).__name__}")
        meta = bl.biglist_meta()
        print(
            f"Metadata detectada: page_size={meta['page_size']}, "
            f"height={meta['height']}, length={meta['length']}"
        )

        print("Probando acceso aleatorio:")
        for idx in [0, 50, 100]:
            val = bl[idx]
            expected = f"item_{idx}"
            assert val == expected, f"Índice {idx}: esperaba {expected}, obtuve {val}"

    print("✅ Portabilidad de Native BigList verificada con éxito.")
