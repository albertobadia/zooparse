# ZooParse Implementation Details

Este documento define las entidades de dominio y sus relaciones para implementar el formato ZooParse según el [RFC-001](file:///Users/bctm/Documents/zooparse/RFC.md).

---

## 1. Arquitectura General

```
┌─────────────────────────────────────────────────────────────┐
│                     ZooParse File                           │
├─────────────────────────────────────────────────────────────┤
│  ┌─────────────────────────────────────────────────────┐    │
│  │            FILE HEADER (64 bytes)                   │    │
│  │  Magic | Version | CreatedAt | UUID | Reserved      │    │
│  └─────────────────────────────────────────────────────┘    │
│                            │                                │
│                            ▼                                │
│  ┌─────────────────────────────────────────────────────┐    │
│  │            DATA REGION (Variable)                   │    │
│  │                                                     │    │
│  │   ┌──────────┐ ┌──────────┐ ┌──────────┐           │    │
│  │   │Primitives│ │ Strings  │ │ Arrays   │           │    │
│  │   │Null,Bool │ │ Binary   │ │ Objects  │           │    │
│  │   │U8-U64    │ │          │ │ Packed   │           │    │
│  │   │I8-I64    │ │          │ │          │           │    │
│  │   │F32,F64   │ │          │ │          │           │    │
│  │   └──────────┘ └──────────┘ └──────────┘           │    │
│  └─────────────────────────────────────────────────────┘    │
│                            │                                │
│                            ▼                                │
│  ┌─────────────────────────────────────────────────────┐    │
│  │            FILE FOOTER (64 bytes)                   │    │
│  │  RootOffset | TxID | Checksum | PrevFooter | Magic  │    │
│  └─────────────────────────────────────────────────────┘    │
└─────────────────────────────────────────────────────────────┘
```

---

## 2. Entidades Principales

### 2.1 File Header

| Campo        | Tipo       | Offset | Tamaño | Descripción                              |
|--------------|------------|--------|--------|------------------------------------------|
| magic        | `[u8; 8]`  | 0      | 8      | Bytes mágicos: `0x5A4F4F010D0A0000`      |
| file_uuid    | `[u8; 16]` | 8      | 16     | UUID único del archivo                   |
| created_at   | `u64`      | 24     | 8      | Timestamp UNIX en nanosegundos           |
| version      | `u32`      | 32     | 4      | Versión del formato (actualmente 1)      |
| reserved     | `[u8; 28]` | 36     | 28     | Reservado (zeros)                        |

**Total: 64 bytes (inmutable)**

---

### 2.2 File Footer

| Campo                  | Tipo       | Offset | Tamaño | Descripción                                   |
|------------------------|------------|--------|--------|-----------------------------------------------|
| root_offset            | `u64`      | 0      | 8      | Offset al Object/Array raíz                   |
| transaction_id         | `u64`      | 8      | 8      | ID monotónico de la última transacción        |
| checksum               | `u64`      | 16     | 8      | XXHash64 de los bytes 0-55 del footer         |
| previous_footer_offset | `u64`      | 24     | 8      | Offset al footer anterior (0 = ninguno)       |
| reserved               | `[u8; 24]` | 32     | 24     | Reservado (zeros)                             |
| magic                  | `[u8; 8]`  | 56     | 8      | Mismo que header: `0x5A4F4F010D0A0000`        |

**Total: 64 bytes**

---

### 2.3 ZooType (Tag Enum)

Representa el tipo de cada valor. Ocupa 1 byte.

```rust
#[repr(u8)]
enum ZooType {
    Null     = 0x00,
    Bool     = 0x01,
    U8       = 0x02,
    U16      = 0x03,
    U32      = 0x04,
    U64      = 0x05,
    I8       = 0x06,
    I16      = 0x07,
    I32      = 0x08,
    I64      = 0x09,
    F32      = 0x0A,
    F64      = 0x0B,
    String   = 0x0C,
    Binary   = 0x0D,
    Array    = 0x0E,
    Object   = 0x0F,
    PackedU8  = 0x10,
    PackedU16 = 0x11,
    PackedU32 = 0x12,
    PackedU64 = 0x13,
    PackedI8  = 0x14,
    PackedI16 = 0x15,
    PackedI32 = 0x16,
    PackedI64 = 0x17,
    PackedF32 = 0x18,
    PackedF64 = 0x19,
}
```

---

### 2.4 ZooValue (Union de Valores)

Representa cualquier valor serializable en el formato.

```
                              ZooValue (enum)
                                   │
       ┌───────────────────────────┼───────────────────────────┐
       │                           │                           │
   Primitivos               Variable Length              Compound
       │                           │                           │
   ┌───┴───┐                   ┌───┴───┐                   ┌───┴───┐
   │       │                   │       │                   │       │
┌──┴──┐ ┌──┴──┐             ┌──┴──┐ ┌──┴──┐             ┌──┴──┐ ┌──┴──┐
│Null │ │Bool │             │Str  │ │Bin  │             │Array│ │Obj  │
└─────┘ └─────┘             └─────┘ └─────┘             └─────┘ └─────┘

┌───────────────────────────────────────────────────────────────────┐
│                        Numeric Types                              │
├─────────┬─────────┬─────────┬─────────┬─────────┬─────────────────┤
│   U8    │   U16   │   U32   │   U64   │   I8    │   I16           │
│   I32   │   I64   │   F32   │   F64   │         │                 │
└─────────┴─────────┴─────────┴─────────┴─────────┴─────────────────┘

┌───────────────────────────────────────────────────────────────────┐
│                       Packed Arrays                               │
├──────────┬──────────┬──────────┬──────────┬──────────┬────────────┤
│ PackedU8 │ PackedU16│ PackedU32│ PackedU64│ PackedI8 │ PackedI16  │
│ PackedI32│ PackedI64│ PackedF32│ PackedF64│          │            │
└──────────┴──────────┴──────────┴──────────┴──────────┴────────────┘
```

---

## 3. Layouts de Memoria

### 3.1 Primitivos de Tamaño Fijo (8 bytes)

```
[ Tag (1B) ] [ Padding ] [ Value ]
```

| Tipo   | Padding | Value Size | Total |
|--------|---------|------------|-------|
| Null   | 7       | 0          | 8     |
| Bool   | 6       | 1          | 8     |
| U8/I8  | 6       | 1          | 8     |
| U16/I16| 5       | 2          | 8     |
| U32/I32| 3       | 4          | 8     |
| F32    | 3       | 4          | 8     |

### 3.2 Primitivos de 16 bytes

```
[ Tag (1B) ] [ Padding (7B) ] [ Value (8B) ]
```

| Tipo   | Padding | Value Size | Total |
|--------|---------|------------|-------|
| U64/I64| 7       | 8          | 16    |
| F64    | 7       | 8          | 16    |

### 3.3 Variable Length (String/Binary)

```
[ Tag (1B) ] [ Reserved (7B) ] [ Length (8B) ] [ Bytes... ] [ Padding ]
```

- Header: 16 bytes fijos
- Payload: `length` bytes
- Padding: `(8 - (offset + length) % 8) % 8` bytes

### 3.4 Array

```
[ Tag (1B) ] [ Reserved (7B) ] [ Count (8B) ] [ Offset₀ (8B) ] [ Offset₁ (8B) ] ...
```

- Header: 16 bytes (tag + reserved + count)
- Offsets: `count × 8` bytes

### 3.5 Object

```
[ Tag (1B) ] [ Reserved (7B) ] [ Count (8B) ]
  [ KeyOffset₀ (8B) ] [ ValOffset₀ (8B) ]
  [ KeyOffset₁ (8B) ] [ ValOffset₁ (8B) ]
  ...
```

- Header: 16 bytes
- Entries: `count × 16` bytes (key offset + value offset)
- **Invariante**: Keys ordenadas lexicográficamente, sin duplicados

### 3.6 Packed Arrays

```
[ Tag (1B) ] [ Reserved (7B) ] [ Count (8B) ] [ Value₀ ] [ Value₁ ] ... [ Padding ]
```

- Header: 16 bytes
- Data: `count × element_size` bytes
- Padding para alineación a 8 bytes

---

## 4. Relaciones entre Entidades

```
┌─────────────────────────────────────────────────────────────────────────┐
│                        ENTITY RELATIONSHIPS                             │
└─────────────────────────────────────────────────────────────────────────┘

    ZooFile
       │
       ├──────────────────┐ contains (1:1)
       │                  ▼
       │            FileHeader
       │
       ├──────────────────┐ contains (1:N)
       │                  ▼
       │             ZooValue ─────────────────────────┐
       │                 ▲                             │
       │                 │ root_offset (1:1)           │
       │                 │                             │
       └─────────────────┤ ends_with (1:1)             │
                         ▼                             │
                   FileFooter                          │
                         │                             │
                         │ previous_footer (0:1)       │
                         ▼                             │
                   FileFooter (previous)               │
                                                       │
    ┌──────────────────────────────────────────────────┘
    │
    ▼
  Object ────────────────────────────────────────────────┐
    │                                                    │
    ├─── key_offsets (1:N) ──────► ZooString             │
    │                                                    │
    └─── value_offsets (1:N) ───► ZooValue               │
                                                         │
  Array ─────────────────────────────────────────────────┤
    │                                                    │
    └─── item_offsets (1:N) ────► ZooValue ◄─────────────┘
```

---

## 5. Entidades de Runtime

### 5.1 ZooFile (Manejo de archivo)

Representa un archivo ZooParse abierto.

| Campo         | Tipo              | Descripción                           |
|---------------|-------------------|---------------------------------------|
| path          | `PathBuf`         | Ruta al archivo                       |
| mmap          | `Mmap`            | Memory-mapped region                  |
| header        | `FileHeader`      | Header parseado                       |
| current_footer| `FileFooter`      | Footer actual (snapshot)              |

### 5.2 ZooReader (Lectura zero-copy)

Provee acceso de solo lectura al archivo.

| Campo      | Tipo           | Descripción                              |
|------------|----------------|------------------------------------------|
| file       | `&ZooFile`     | Referencia al archivo                    |
| root       | `ValueRef`     | Referencia al valor raíz                 |

### 5.3 ZooWriter (Escritura transaccional)

Maneja escrituras append-only con transacciones.

| Campo           | Tipo            | Descripción                            |
|-----------------|-----------------|----------------------------------------|
| file            | `File`          | Handle del archivo                     |
| buffer          | `Vec<u8>`       | Buffer de escritura                    |
| next_offset     | `u64`           | Próximo offset de escritura            |
| transaction_id  | `u64`           | ID de la transacción actual            |

### 5.4 ValueRef (Referencia lazy a valor)

Representa una referencia zero-copy a un valor en el mmap.

| Campo   | Tipo        | Descripción                               |
|---------|-------------|-------------------------------------------|
| offset  | `u64`       | Offset en el archivo                      |
| tag     | `ZooType`   | Tipo del valor                            |

---

## 6. Errores

```rust
#[derive(Debug, thiserror::Error)]
enum ZooError {
    #[error("Invalid magic bytes")]
    InvalidMagic,
    
    #[error("Unsupported format version {0} (expected 1)")]
    UnsupportedVersion(u32),
    
    #[error("Invalid footer checksum")]
    InvalidChecksum,
    
    #[error("Invalid UTF-8 in string at offset {0}")]
    InvalidUtf8(u64),
    
    #[error("Invalid tag byte: 0x{0:02X}")]
    InvalidTag(u8),
    
    #[error("Offset {0} out of bounds (file size: {1})")]
    OffsetOutOfBounds(u64, u64),
    
    #[error("Max nesting depth exceeded ({0} levels)")]
    MaxNestingExceeded(u8),
    
    #[error("String/Binary length exceeds limit: {0}")]
    LengthExceedsLimit(u64),
    
    #[error("Array/Object count exceeds limit: {0}")]
    CountExceedsLimit(u64),
    
    #[error("Duplicate key in object: {0}")]
    DuplicateKey(String),
    
    #[error("Object keys not sorted")]
    KeysNotSorted,
    
    #[error("Root must be Object or Array, found {0:?}")]
    InvalidRootType(ZooType),
    
    #[error("File appears corrupted: trailing garbage after footer")]
    TrailingGarbage,
    
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}
```

---

## 7. Límites y Constantes

```rust
mod limits {
    pub const MAX_STRING_LENGTH: u64 = u32::MAX as u64;      // ~4.3 GB
    pub const MAX_BINARY_LENGTH: u64 = u32::MAX as u64;      // ~4.3 GB
    pub const MAX_ARRAY_COUNT: u64 = u32::MAX as u64;        // ~4.3 billion
    pub const MAX_OBJECT_COUNT: u64 = u32::MAX as u64;       // ~4.3 billion
    pub const MAX_PACKED_COUNT: u64 = u32::MAX as u64;       // ~4.3 billion
    pub const MAX_FILE_SIZE: u64 = (1 << 48) - 1;            // ~256 TB
    pub const MAX_NESTING_DEPTH: u8 = 255;
}

mod constants {
    pub const MAGIC: [u8; 8] = [0x5A, 0x4F, 0x4F, 0x01, 0x0D, 0x0A, 0x00, 0x00];
    pub const VERSION: u32 = 1;
    pub const HEADER_SIZE: usize = 64;
    pub const FOOTER_SIZE: usize = 64;
    pub const ALIGNMENT: usize = 8;
}
```

---

## 8. Flujo de Operaciones

### 8.1 Lectura

```
READ FLOW:
══════════

  User                Reader              File               Mmap
   │                    │                  │                  │
   │  open(path)        │                  │                  │
   │───────────────────►│                  │                  │
   │                    │  mmap file       │                  │
   │                    │─────────────────►│                  │
   │                    │                  │  create mapping  │
   │                    │                  │─────────────────►│
   │                    │                  │                  │
   │                    │  read header @ 0 │                  │
   │                    │─────────────────►│                  │
   │                    │                  │                  │
   │                    │  read footer @ EOF-64               │
   │                    │─────────────────►│                  │
   │                    │                  │                  │
   │                    │  validate magic + checksum          │
   │                    │◄────────────────────────────────────│
   │                    │                  │                  │
   │                    │  [if invalid: scan backwards]       │
   │                    │                  │                  │
   │  ZooReader ready   │                  │                  │
   │◄───────────────────│                  │                  │
   │                    │                  │                  │
   │  get_root()        │                  │                  │
   │───────────────────►│                  │                  │
   │                    │  read at root_offset                │
   │                    │─────────────────────────────────────►
   │  ValueRef          │                  │                  │
   │◄───────────────────│                  │                  │
```

### 8.2 Escritura

```
WRITE FLOW:
═══════════

  User                Writer              File               Buffer
   │                    │                  │                  │
   │  begin_transaction │                  │                  │
   │───────────────────►│                  │                  │
   │                    │  acquire lock    │                  │
   │                    │─────────────────►│                  │
   │                    │  read footer     │                  │
   │                    │─────────────────►│                  │
   │                    │                  │                  │
   │  write_value(v1)   │                  │                  │
   │───────────────────►│  serialize       │                  │
   │                    │─────────────────────────────────────►
   │  write_value(v2)   │                  │                  │
   │───────────────────►│  serialize       │                  │
   │                    │─────────────────────────────────────►
   │  ...               │                  │                  │
   │                    │                  │                  │
   │  commit()          │                  │                  │
   │───────────────────►│  create footer   │                  │
   │                    │─────────────────────────────────────►
   │                    │  append buffer   │                  │
   │                    │─────────────────►│◄─────────────────│
   │                    │  append footer   │                  │
   │                    │─────────────────►│                  │
   │                    │  fsync           │                  │
   │                    │─────────────────►│                  │
   │                    │  release lock    │                  │
   │                    │─────────────────►│                  │
   │  new transaction_id│                  │                  │
   │◄───────────────────│                  │                  │
```

---

## 9. Estructura de Módulos Propuesta

```
src/zooparse_core/src/
├── lib.rs              # Entry point, PyO3 bindings
├── types/
│   ├── mod.rs
│   ├── tag.rs          # ZooType enum
│   ├── value.rs        # ZooValue enum
│   ├── header.rs       # FileHeader
│   └── footer.rs       # FileFooter
├── io/
│   ├── mod.rs
│   ├── reader.rs       # ZooReader, ValueRef
│   └── writer.rs       # ZooWriter, serialization
├── validation/
│   ├── mod.rs
│   └── limits.rs       # Limit checks
├── error.rs            # ZooError
└── constants.rs        # Magic, version, sizes
```

---

## 10. Decisiones de Diseño

### 10.1 String Interning

**Decisión**: Interning manual por parte del usuario.

El Writer devuelve el offset de cada valor escrito. El usuario puede reutilizar ese offset 
para apuntar al mismo valor desde múltiples lugares.

```rust
let name_offset = writer.write_string("Alice")?;

let obj1 = writer.write_object(&[("name", name_offset)])?;
let obj2 = writer.write_object(&[("author", name_offset)])?; // reutiliza el offset
```

**Rationale**: Consistente con la filosofía "No Implicit Magic" del RFC.

---

### 10.2 Validación UTF-8

**Decisión**: Validar UTF-8 solo al escribir.

El Reader asume que el archivo es válido si fue creado con el Writer oficial.

**Rationale**: Máximo performance en lectura, consistente con zero-copy.

---

### 10.3 API de Python

**Decisión**: Lazy loading con tipos Python nativos + acceso a ValueRef.

Los objetos se comportan como tipos Python (`dict`, `list`) pero leen lazy del mmap.
El usuario puede acceder al `ValueRef` subyacente si necesita el offset o tipo raw.

```python
zoo_data = zooparse.open("data.zoo")
root = zoo_data.root                  # Lazy, parece dict

name = root["user"]["name"]           # Lee bajo demanda -> str
ages = root["ages"]                   # Se comporta como list

ref = root["user"]._ref               # Acceso a ValueRef (offset, tag)
```

---

### 10.4 Compaction

**Decisión**: Disponible en CLI y API.

```bash
zooparse compact input.zoo output.zoo
```

```python
zooparse.compact("input.zoo", "output.zoo")
```

> [!WARNING]
> Compaction es una operación destructiva que elimina el historial de transacciones.
> Después de compactar, no es posible volver a snapshots anteriores.

---

### 10.4.1 Reparación de archivos corruptos

Si un archivo está corrupto (ej: write incompleto), se lanza `TrailingGarbage`.

Utilidades disponibles en CLI y API:

```bash
zooparse repair input.zoo output.zoo           # Copia al último snapshot válido
zooparse repair input.zoo output.zoo --tx=5    # Vuelve a transacción específica
```

```python
zooparse.repair("input.zoo", "output.zoo")              # Último snapshot válido
zooparse.repair("input.zoo", "output.zoo", tx_id=5)     # Transacción específica
```

---

### 10.5 Memory Safety

**Decisión**: Snapshot inmutable con refresh manual.

- Al abrir el archivo, se copia el footer actual a RAM (snapshot)
- El snapshot es inmutable durante la vida del Reader
- El usuario llama `.refresh()` para ver nuevas transacciones
- El modelo append-only garantiza que el snapshot sigue siendo válido

---

### 10.6 Writer API en Python

**Decisión**: API unificada con conversión automática.

```python
with zooparse.open("data.zoo") as zoo_data:
    zoo_data.root = {"name": "Alice", "ages": [25, 30]}
```

- El `with` hace commit automático al salir
- Conversión automática de tipos Python a ZooValue
- Para control fino (reutilizar offsets), se exponen métodos adicionales

---

### 10.7 Ciclos en estructuras

**Decisión**: Permitir ciclos, documentar el límite.

Si el usuario reutiliza offsets manualmente puede crear grafos cíclicos.
El Reader usa MAX_NESTING_DEPTH (255) para prevenir loops infinitos durante traversal.

---

### 10.8 Refresh

**Decisión**: Recrear el mmap completo al hacer `.refresh()`.

Cuando el usuario llama `.refresh()`:
1. Se cierra el mmap actual
2. Se crea un nuevo mmap del archivo completo (puede haber crecido)
3. Se lee el footer actual como nuevo snapshot

El costo de recrear el mmap es despreciable (~microsegundos) ya que el OS no copia datos.

---

### 10.9 Conversión de tipos Python

**Decisión**: Tipos máximo por defecto con helpers para especificar.

| Python | ZooValue |
|--------|----------|
| `int` | I64 |
| `float` | F64 |
| `bool` | Bool |
| `None` | Null |
| `str` | String |
| `bytes` | Binary |
| `list` | Array |
| `dict` | Object |

Para tipos específicos:
```python
zoo.u8(255)      # → U8
zoo.f32(3.14)    # → F32
zoo.i16(-100)    # → I16
```

---

### 10.10 Packed Arrays

**Decisión**: Solo helper explícito por ahora.

```python
zoo_data.root = {"values": zoo.packed_u64([1, 2, 3])}
```

Conversión automática de numpy queda para futuras versiones.

---

### 10.11 Modos de apertura

**Decisión**: Lectura + escritura, crea si no existe.

```python
zooparse.open("data.zoo")  # Abre o crea, permite leer y escribir
```

---

## 11. Referencias

- [RFC-001: ZooParse Architecture](file:///Users/bctm/Documents/zooparse/RFC.md)
- [XXHash64](https://xxhash.com/) - Algoritmo de checksum
- [mmap](https://man7.org/linux/man-pages/man2/mmap.2.html) - Memory mapping
