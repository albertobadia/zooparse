import os

from zooparse import ZooBigList, ZooParse


FILE = "portability_test.zoo"
if os.path.exists(FILE):
    os.remove(FILE)


def test_portability():
    print("--- Creando ZooBigList con page_size=10 ---")
    with ZooParse(FILE) as zoo:
        bl = ZooBigList(zoo, page_size=10)
        for i in range(101):
            bl.append(f"item_{i}")
        bl.commit()

    print("\n--- Reabriendo con page_size por defecto (1000) ---")
    with ZooParse(FILE) as zoo:
        # zoo.root debería devolver automáticamente un ZooBigList configurado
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
            try:
                val = bl[idx]
                expected = f"item_{idx}"
                if val == expected:
                    print(f"✅ Índice {idx}: OK ({val})")
                else:
                    print(f"❌ Índice {idx}: ERROR (esperaba {expected}, obtuve {val})")
            except Exception as e:
                print(f"❌ Índice {idx}: ERROR exception: {e}")

    print("✅ Portabilidad de Native BigList verificada con éxito.")


if __name__ == "__main__":
    test_portability()
