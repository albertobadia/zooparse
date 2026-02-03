mod constants;
mod error;
mod io;
mod types;

pub use constants::*;
pub use error::{Result, ZooError};
pub use io::{BigListBuilder, ValueRef, ZooReader, ZooWriter};
pub use types::{FileFooter, FileHeader, ZooType, ZooValue};

#[cfg(not(test))]
mod python_bindings {
    use super::*;
    use pyo3::exceptions::{PyIOError, PyIndexError, PyKeyError, PyRuntimeError, PyValueError};
    use pyo3::prelude::*;
    use pyo3::types::{PyBool, PyBytes, PyDict, PyList, PySlice, PyString};
    use std::path::PathBuf;
    use std::sync::{Arc, RwLock};

    macro_rules! handle_packed_extract {
    ($py:expr, $value_ref:expr, $tag:expr, $($variant:ident => $method:ident),* $(,)?) => {
        match $tag {
            $(ZooType::$variant => Ok(PyList::new(
                $py,
                $value_ref.to_value()?.$method().unwrap(),
            )?
            .into_any()
            .unbind()),)*
            _ => unreachable!(),
        }
    }
}

    fn extract_packed(py: Python<'_>, value_ref: ValueRef<'_>, tag: ZooType) -> PyResult<PyObject> {
        handle_packed_extract!(
            py, value_ref, tag,
            PackedU8 => into_packed_u8,
            PackedU16 => into_packed_u16,
            PackedU32 => into_packed_u32,
            PackedU64 => into_packed_u64,
            PackedI8 => into_packed_i8,
            PackedI16 => into_packed_i16,
            PackedI32 => into_packed_i32,
            PackedI64 => into_packed_i64,
            PackedF32 => into_packed_f32,
            PackedF64 => into_packed_f64,
        )
    }

    macro_rules! py_writer_impl {
    ({ $($manual:item)* } ; { $($method:ident, $ty:ty),* $(,)? }) => {
        #[pymethods]
        impl PyZooWriter {
            $($manual)*

            $(
                fn $method(&mut self, values: Vec<$ty>) -> PyResult<u64> {
                    let writer = self
                        .inner
                        .as_mut()
                        .ok_or_else(|| PyRuntimeError::new_err("Writer closed"))?;
                    Ok(writer.$method(&values)?)
                }
            )*
        }
    }
}

    impl From<ZooError> for PyErr {
        fn from(err: ZooError) -> PyErr {
            match &err {
                ZooError::Io(_) => PyIOError::new_err(err.to_string()),
                ZooError::InvalidMagic
                | ZooError::UnsupportedVersion(_)
                | ZooError::InvalidChecksum
                | ZooError::InvalidTag(_)
                | ZooError::InvalidUtf8(_)
                | ZooError::OffsetOutOfBounds(_, _)
                | ZooError::OutOfBounds(_, _) => PyValueError::new_err(err.to_string()),
                _ => PyRuntimeError::new_err(err.to_string()),
            }
        }
    }

    #[pyclass]
    struct PyZooReader {
        inner: Arc<RwLock<ZooReader>>,
    }

    #[pymethods]
    impl PyZooReader {
        #[new]
        fn new(path: &str) -> PyResult<Self> {
            let reader = ZooReader::open(path)?;
            Ok(Self {
                inner: Arc::new(RwLock::new(reader)),
            })
        }

        #[getter]
        fn transaction_id(&self) -> PyResult<u64> {
            let reader = self
                .inner
                .read()
                .map_err(|_| PyRuntimeError::new_err("Poisoned lock"))?;
            Ok(reader.transaction_id())
        }

        #[getter]
        fn root(&self) -> PyResult<PyObject> {
            let reader = self
                .inner
                .read()
                .map_err(|_| PyRuntimeError::new_err("Poisoned lock"))?;
            let root_ref = reader.root();
            let offset = root_ref.offset();
            drop(reader);

            Python::with_gil(|py| {
                let val_ref = PyValueRef {
                    reader: self.inner.clone(),
                    offset,
                };
                Ok(val_ref.into_pyobject(py)?.into_any().unbind())
            })
        }

        fn refresh(&mut self) -> PyResult<bool> {
            let mut reader = self
                .inner
                .write()
                .map_err(|_| PyRuntimeError::new_err("Poisoned lock"))?;
            Ok(reader.refresh()?)
        }

        fn has_trailing_garbage(&self) -> PyResult<bool> {
            let reader = self
                .inner
                .read()
                .map_err(|_| PyRuntimeError::new_err("Poisoned lock"))?;
            Ok(reader.has_trailing_garbage())
        }

        fn get_value_at(&self, offset: u64) -> PyResult<PyObject> {
            Python::with_gil(|py| {
                let val_ref = PyValueRef {
                    reader: self.inner.clone(),
                    offset,
                };
                Ok(val_ref.into_pyobject(py)?.into_any().unbind())
            })
        }
    }

    #[pyclass]
    struct PyValueRef {
        reader: Arc<RwLock<ZooReader>>,
        offset: u64,
    }

    #[pymethods]
    impl PyValueRef {
        fn __repr__(&self) -> PyResult<String> {
            Ok(format!("<ZooValueRef at offset {}>", self.offset))
        }

        fn offset(&self) -> u64 {
            self.offset
        }

        fn to_python(&self, py: Python<'_>) -> PyResult<PyObject> {
            let reader = self
                .reader
                .read()
                .map_err(|_| PyRuntimeError::new_err("Poisoned lock"))?;
            let value_ref = ValueRef::new(&reader, self.offset);
            let zoo_value = value_ref.to_value()?;
            zoo_value_to_python(py, &zoo_value)
        }

        #[getter]
        fn native(&self, py: Python<'_>) -> PyResult<PyObject> {
            self.to_python(py)
        }

        fn __getitem__(&self, key: &Bound<'_, PyAny>, py: Python<'_>) -> PyResult<PyObject> {
            let reader = self
                .reader
                .read()
                .map_err(|_| PyRuntimeError::new_err("Poisoned lock"))?;
            let value_ref = ValueRef::new(&reader, self.offset);
            let tag = value_ref.tag()?;

            if let Ok(slice) = key.downcast::<PySlice>() {
                return {
                    macro_rules! handle_slice {
                        ($len:expr, $get_fn:expr, $conv_fn:expr) => {{
                            let indices = slice.indices($len as isize)?;
                            let list = PyList::empty(py);
                            let mut i = indices.start;
                            while if indices.step > 0 {
                                i < indices.stop
                            } else {
                                i > indices.stop
                            } {
                                let item = $get_fn(i)?;
                                list.append($conv_fn(py, item)?)?;
                                i += indices.step;
                            }
                            Ok(list.into_any().unbind())
                        }};
                    }

                    match tag {
                        ZooType::Array => handle_slice!(
                            value_ref.array_len()?,
                            |i| value_ref.array_get(i as usize),
                            |py, item| extract_value(py, self.reader.clone(), item)
                        ),
                        _ if tag.is_packed() => handle_slice!(
                            value_ref.packed_len()?,
                            |i| value_ref.packed_get(i as usize),
                            |py, val| zoo_value_to_python(py, &val)
                        ),
                        ZooType::BigList => handle_slice!(
                            {
                                let (_, _, length, _) = value_ref.biglist_meta()?;
                                length
                            },
                            |i| value_ref.biglist_get(i as u64),
                            |py, item| extract_value(py, self.reader.clone(), item)
                        ),
                        _ => Err(PyRuntimeError::new_err("Value is not sliceable")),
                    }
                };
            }

            match tag {
                ZooType::Array => {
                    let index = key
                        .extract::<usize>()
                        .map_err(|_| PyIndexError::new_err("Array index must be an integer"))?;
                    let item_ref = value_ref.array_get(index).map_err(|e| match e {
                        ZooError::OffsetOutOfBounds(_, _) => {
                            PyIndexError::new_err("Array index out of range")
                        }
                        _ => e.into(),
                    })?;
                    extract_value(py, self.reader.clone(), item_ref)
                }
                ZooType::Object => {
                    let key_str = key
                        .extract::<String>()
                        .map_err(|_| PyKeyError::new_err("Object key must be a string"))?;
                    match value_ref.object_get(&key_str)? {
                        Some(item_ref) => extract_value(py, self.reader.clone(), item_ref),
                        None => Err(PyKeyError::new_err(key_str)),
                    }
                }
                _ if tag.is_packed() => {
                    let index = key
                        .extract::<usize>()
                        .map_err(|_| PyIndexError::new_err("Array index must be an integer"))?;
                    let val = value_ref.packed_get(index).map_err(|e| match e {
                        ZooError::OffsetOutOfBounds(_, _) => {
                            PyIndexError::new_err("Array index out of range")
                        }
                        _ => e.into(),
                    })?;
                    zoo_value_to_python(py, &val)
                }
                ZooType::BigList => {
                    let index = key
                        .extract::<u64>()
                        .map_err(|_| PyIndexError::new_err("BigList index must be an integer"))?;
                    self.biglist_get(index, py)
                }
                _ => Err(PyRuntimeError::new_err(
                    "Value is not a container (Array, Object, or BigList)",
                )),
            }
        }

        fn __contains__(&self, key: &Bound<'_, PyAny>, py: Python<'_>) -> PyResult<bool> {
            let reader = self
                .reader
                .read()
                .map_err(|_| PyRuntimeError::new_err("Poisoned lock"))?;
            let value_ref = ValueRef::new(&reader, self.offset);
            let tag = value_ref.tag()?;

            match tag {
                ZooType::Object => {
                    let key_str = key
                        .extract::<String>()
                        .map_err(|_| PyKeyError::new_err("Object key must be a string"))?;
                    Ok(value_ref.object_get(&key_str)?.is_some())
                }
                ZooType::Array => {
                    let val = self.to_python(py)?;
                    let bound = val.bind(py);
                    bound.contains(key)
                }
                _ if tag.is_packed() => {
                    let val = self.to_python(py)?;
                    let bound = val.bind(py);
                    bound.contains(key)
                }
                _ => Ok(false),
            }
        }

        #[pyo3(signature = (key, default=None))]
        fn get(
            &self,
            key: String,
            default: Option<PyObject>,
            py: Python<'_>,
        ) -> PyResult<PyObject> {
            let reader = self
                .reader
                .read()
                .map_err(|_| PyRuntimeError::new_err("Poisoned lock"))?;
            let value_ref = ValueRef::new(&reader, self.offset);
            if value_ref.tag()? != ZooType::Object {
                return Err(PyRuntimeError::new_err("Value is not an Object"));
            }

            match value_ref.object_get(&key)? {
                Some(item_ref) => extract_value(py, self.reader.clone(), item_ref),
                None => Ok(default.unwrap_or_else(|| py.None())),
            }
        }

        fn items(&self, py: Python<'_>) -> PyResult<PyObject> {
            let reader = self
                .reader
                .read()
                .map_err(|_| PyRuntimeError::new_err("Poisoned lock"))?;
            let value_ref = ValueRef::new(&reader, self.offset);
            if value_ref.tag()? != ZooType::Object {
                return Err(PyRuntimeError::new_err("Value is not an Object"));
            }

            let list = PyList::empty(py);
            for (key, val_ref) in value_ref.object_iter()? {
                let key_py = PyString::new(py, key).into_any();
                let val_py = extract_value(py, self.reader.clone(), val_ref)?;
                let tuple = (key_py, val_py).into_pyobject(py)?;
                list.append(tuple)?;
            }
            Ok(list.into_any().unbind())
        }

        fn values(&self, py: Python<'_>) -> PyResult<PyObject> {
            let reader = self
                .reader
                .read()
                .map_err(|_| PyRuntimeError::new_err("Poisoned lock"))?;
            let value_ref = ValueRef::new(&reader, self.offset);
            if value_ref.tag()? != ZooType::Object {
                return Err(PyRuntimeError::new_err("Value is not an Object"));
            }

            let list = PyList::empty(py);
            for (_, val_ref) in value_ref.object_iter()? {
                list.append(extract_value(py, self.reader.clone(), val_ref)?)?;
            }
            Ok(list.into_any().unbind())
        }

        fn __len__(&self) -> PyResult<usize> {
            let reader = self
                .reader
                .read()
                .map_err(|_| PyRuntimeError::new_err("Poisoned lock"))?;
            let value_ref = ValueRef::new(&reader, self.offset);
            let tag = value_ref.tag()?;

            match tag {
                ZooType::Array => Ok(value_ref.array_len()?),
                ZooType::Object => Ok(value_ref.object_len()?),
                ZooType::String => Ok(value_ref.as_str()?.len()),
                ZooType::Binary => Ok(value_ref.as_binary()?.len()),
                ZooType::PackedU8
                | ZooType::PackedU16
                | ZooType::PackedU32
                | ZooType::PackedU64
                | ZooType::PackedI8
                | ZooType::PackedI16
                | ZooType::PackedI32
                | ZooType::PackedI64
                | ZooType::PackedF32
                | ZooType::PackedF64 => Ok(value_ref.packed_len()?),
                ZooType::BigList => {
                    let (_, _, length, _) = value_ref.biglist_meta()?;
                    Ok(length as usize)
                }
                _ => Err(PyRuntimeError::new_err("Value has no length")),
            }
        }

        fn is_array(&self) -> PyResult<bool> {
            let reader = self
                .reader
                .read()
                .map_err(|_| PyRuntimeError::new_err("Poisoned lock"))?;
            let value_ref = ValueRef::new(&reader, self.offset);
            let tag = value_ref.tag()?;
            Ok(tag == ZooType::Array || tag.is_packed())
        }

        fn is_object(&self) -> PyResult<bool> {
            let reader = self
                .reader
                .read()
                .map_err(|_| PyRuntimeError::new_err("Poisoned lock"))?;
            let value_ref = ValueRef::new(&reader, self.offset);
            Ok(value_ref.tag()? == ZooType::Object)
        }

        fn is_biglist(&self) -> PyResult<bool> {
            let reader = self
                .reader
                .read()
                .map_err(|_| PyRuntimeError::new_err("Poisoned lock"))?;
            let value_ref = ValueRef::new(&reader, self.offset);
            Ok(value_ref.tag()? == ZooType::BigList)
        }

        fn biglist_meta(&self) -> PyResult<PyObject> {
            let reader = self
                .reader
                .read()
                .map_err(|_| PyRuntimeError::new_err("Poisoned lock"))?;
            let value_ref = ValueRef::new(&reader, self.offset);
            let (ps, h, l, tr) = value_ref.biglist_meta()?;
            Python::with_gil(|py| {
                let dict = PyDict::new(py);
                dict.set_item("page_size", ps)?;
                dict.set_item("height", h)?;
                dict.set_item("length", l)?;
                dict.set_item("tree_root", tr)?;
                Ok(dict.into_any().unbind())
            })
        }

        fn biglist_get(&self, index: u64, py: Python<'_>) -> PyResult<PyObject> {
            let reader = self
                .reader
                .read()
                .map_err(|_| PyRuntimeError::new_err("Poisoned lock"))?;
            let value_ref = ValueRef::new(&reader, self.offset);
            let item_ref = value_ref.biglist_get(index)?;
            extract_value(py, self.reader.clone(), item_ref)
        }

        fn keys(&self, _py: Python<'_>) -> PyResult<Vec<String>> {
            let reader = self
                .reader
                .read()
                .map_err(|_| PyRuntimeError::new_err("Poisoned lock"))?;
            let value_ref = ValueRef::new(&reader, self.offset);
            if value_ref.tag()? != ZooType::Object {
                return Err(PyRuntimeError::new_err("Value is not an Object"));
            }
            Ok(value_ref
                .object_keys()?
                .into_iter()
                .map(String::from)
                .collect())
        }

        fn __iter__(&self, py: Python<'_>) -> PyResult<PyObject> {
            let reader = self
                .reader
                .read()
                .map_err(|_| PyRuntimeError::new_err("Poisoned lock"))?;
            let value_ref = ValueRef::new(&reader, self.offset);
            let tag = value_ref.tag()?;

            match tag {
                ZooType::Array => {
                    let length = value_ref.array_len()? as u64;
                    Ok(PyValueRefIter {
                        reader: self.reader.clone(),
                        offset: self.offset,
                        index: 0,
                        length,
                        tag,
                    }
                    .into_pyobject(py)?
                    .into_any()
                    .unbind())
                }
                ZooType::BigList => {
                    let length = value_ref.biglist_meta()?.2;
                    Ok(PyValueRefIter {
                        reader: self.reader.clone(),
                        offset: self.offset,
                        index: 0,
                        length,
                        tag,
                    }
                    .into_pyobject(py)?
                    .into_any()
                    .unbind())
                }
                _ if tag.is_packed() => {
                    let length = value_ref.packed_len()? as u64;
                    Ok(PyValueRefIter {
                        reader: self.reader.clone(),
                        offset: self.offset,
                        index: 0,
                        length,
                        tag,
                    }
                    .into_pyobject(py)?
                    .into_any()
                    .unbind())
                }
                ZooType::Object => {
                    let keys = value_ref.object_keys()?;
                    let py_keys = PyList::new(py, keys)?;
                    Ok(py_keys.call_method0("__iter__")?.unbind())
                }
                _ => Err(PyRuntimeError::new_err("Value is not iterable")),
            }
        }

        fn __eq__(&self, other: &Bound<'_, PyAny>, py: Python<'_>) -> PyResult<bool> {
            let self_val = self.to_python(py)?;
            let self_bound = self_val.bind(py);
            let result = self_bound.eq(other)?;
            Ok(result)
        }
    }

    #[pyclass]
    struct PyValueRefIter {
        reader: Arc<RwLock<ZooReader>>,
        offset: u64,
        index: u64,
        length: u64,
        tag: ZooType,
    }

    #[pymethods]
    impl PyValueRefIter {
        fn __next__(&mut self, py: Python<'_>) -> PyResult<Option<PyObject>> {
            if self.index >= self.length {
                return Ok(None);
            }

            let reader = self
                .reader
                .read()
                .map_err(|_| PyRuntimeError::new_err("Poisoned lock"))?;
            let value_ref = ValueRef::new(&reader, self.offset);

            let item = match self.tag {
                ZooType::Array => {
                    let item_ref = value_ref.array_get(self.index as usize)?;
                    extract_value(py, self.reader.clone(), item_ref)?
                }
                ZooType::BigList => {
                    let item_ref = value_ref.biglist_get(self.index)?;
                    extract_value(py, self.reader.clone(), item_ref)?
                }
                _ if self.tag.is_packed() => {
                    let val = value_ref.packed_get(self.index as usize)?;
                    zoo_value_to_python(py, &val)?
                }
                _ => return Err(PyRuntimeError::new_err("Value is not iterable")),
            };

            self.index += 1;
            Ok(Some(item))
        }

        fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
            slf
        }
    }

    fn extract_value(
        py: Python<'_>,
        reader_handle: Arc<RwLock<ZooReader>>,
        value_ref: ValueRef<'_>,
    ) -> PyResult<PyObject> {
        let tag = value_ref.tag()?;
        match tag {
            ZooType::Array | ZooType::Object | ZooType::BigList => {
                let py_ref = PyValueRef {
                    reader: reader_handle,
                    offset: value_ref.offset(),
                };
                Ok(py_ref.into_pyobject(py)?.into_any().unbind())
            }
            ZooType::Null => Ok(py.None().into_pyobject(py)?.unbind()),
            ZooType::Bool => Ok(PyBool::new(py, value_ref.as_bool()?)
                .as_any()
                .clone()
                .unbind()),
            ZooType::U8 => Ok(value_ref.as_u8()?.into_pyobject(py)?.into_any().unbind()),
            ZooType::U16 => Ok(value_ref.as_u16()?.into_pyobject(py)?.into_any().unbind()),
            ZooType::U32 => Ok(value_ref.as_u32()?.into_pyobject(py)?.into_any().unbind()),
            ZooType::U64 => Ok(value_ref.as_u64()?.into_pyobject(py)?.into_any().unbind()),
            ZooType::I8 => Ok(value_ref.as_i8()?.into_pyobject(py)?.into_any().unbind()),
            ZooType::I16 => Ok(value_ref.as_i16()?.into_pyobject(py)?.into_any().unbind()),
            ZooType::I32 => Ok(value_ref.as_i32()?.into_pyobject(py)?.into_any().unbind()),
            ZooType::I64 => Ok(value_ref.as_i64()?.into_pyobject(py)?.into_any().unbind()),
            ZooType::F32 => Ok(value_ref.as_f32()?.into_pyobject(py)?.into_any().unbind()),
            ZooType::F64 => Ok(value_ref.as_f64()?.into_pyobject(py)?.into_any().unbind()),
            ZooType::String => Ok(PyString::new(py, value_ref.as_str()?).into_any().unbind()),
            ZooType::Binary => Ok(PyBytes::new(py, value_ref.as_binary()?).into_any().unbind()),
            ZooType::PackedU8
            | ZooType::PackedU16
            | ZooType::PackedU32
            | ZooType::PackedU64
            | ZooType::PackedI8
            | ZooType::PackedI16
            | ZooType::PackedI32
            | ZooType::PackedI64
            | ZooType::PackedF32
            | ZooType::PackedF64 => extract_packed(py, value_ref, tag),
        }
    }

    #[pyclass]
    struct PyZooWriter {
        inner: Option<ZooWriter>,
    }

    py_writer_impl!({
        #[new]
        #[pyo3(signature = (path, create=true))]
        fn new(path: &str, create: bool) -> PyResult<Self> {
            let path_buf = PathBuf::from(path);
            let writer = if create && !path_buf.exists() {
                ZooWriter::create(&path_buf)?
            } else {
                ZooWriter::open(&path_buf)?
            };
            Ok(Self {
                inner: Some(writer),
            })
        }

        fn write(&mut self, py: Python<'_>, value: PyObject) -> PyResult<u64> {
            let writer = self
                .inner
                .as_mut()
                .ok_or_else(|| PyRuntimeError::new_err("Writer already closed"))?;

            let zoo_value = python_to_value(py, &value)?;
            let offset = writer.write_value(&zoo_value)?;
            Ok(offset)
        }

        #[getter]
        fn current_size(&mut self) -> PyResult<u64> {
            let writer = self
                .inner
                .as_mut()
                .ok_or_else(|| PyRuntimeError::new_err("Writer already closed"))?;
            Ok(writer.current_offset())
        }

        fn flush(&mut self) -> PyResult<()> {
            let writer = self
                .inner
                .as_mut()
                .ok_or_else(|| PyRuntimeError::new_err("Writer already closed"))?;

            writer.flush()?;
            Ok(())
        }

        fn commit(&mut self, root_offset: u64) -> PyResult<u64> {
            let writer = self
                .inner
                .as_mut()
                .ok_or_else(|| PyRuntimeError::new_err("Writer already closed"))?;

            let tx_id = writer.commit(root_offset)?;
            Ok(tx_id)
        }

        fn write_array_offsets(&mut self, offsets: Vec<u64>) -> PyResult<u64> {
            let writer = self
                .inner
                .as_mut()
                .ok_or_else(|| PyRuntimeError::new_err("Writer already closed"))?;
            Ok(writer.write_array(&offsets)?)
        }

        fn write_biglist(
            &mut self,
            page_size: u32,
            height: u8,
            length: u64,
            tree_root_offset: u64,
        ) -> PyResult<u64> {
            let writer = self
                .inner
                .as_mut()
                .ok_or_else(|| PyRuntimeError::new_err("Writer already closed"))?;
            Ok(writer.write_biglist(page_size, height, length, tree_root_offset)?)
        }

        fn __enter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
            slf
        }

        fn __exit__(
            &mut self,
            _exc_type: Option<PyObject>,
            _exc_value: Option<PyObject>,
            _traceback: Option<PyObject>,
        ) -> PyResult<bool> {
            self.inner = None;
            Ok(false)
        }
    }; {
        write_packed_u8, u8,
        write_packed_u16, u16,
        write_packed_u32, u32,
        write_packed_u64, u64,
        write_packed_i8, i8,
        write_packed_i16, i16,
        write_packed_i32, i32,
        write_packed_i64, i64,
        write_packed_f32, f32,
        write_packed_f64, f64,
    });

    fn zoo_value_to_python(py: Python<'_>, value: &ZooValue) -> PyResult<PyObject> {
        match value {
            ZooValue::Null => Ok(py.None().into_pyobject(py)?.unbind()),
            ZooValue::Bool(v) => Ok(v.into_pyobject(py)?.to_owned().into_any().unbind()),
            ZooValue::U8(v) => Ok(v.into_pyobject(py)?.into_any().unbind()),
            ZooValue::U16(v) => Ok(v.into_pyobject(py)?.into_any().unbind()),
            ZooValue::U32(v) => Ok(v.into_pyobject(py)?.into_any().unbind()),
            ZooValue::U64(v) => Ok(v.into_pyobject(py)?.into_any().unbind()),
            ZooValue::I8(v) => Ok(v.into_pyobject(py)?.into_any().unbind()),
            ZooValue::I16(v) => Ok(v.into_pyobject(py)?.into_any().unbind()),
            ZooValue::I32(v) => Ok(v.into_pyobject(py)?.into_any().unbind()),
            ZooValue::I64(v) => Ok(v.into_pyobject(py)?.into_any().unbind()),
            ZooValue::F32(v) => Ok(v.into_pyobject(py)?.into_any().unbind()),
            ZooValue::F64(v) => Ok(v.into_pyobject(py)?.into_any().unbind()),
            ZooValue::String(v) => Ok(PyString::new(py, v).into_any().unbind()),
            ZooValue::Binary(v) => Ok(PyBytes::new(py, v).into_any().unbind()),
            ZooValue::Array(items) => {
                let list = PyList::empty(py);
                for item in items {
                    list.append(zoo_value_to_python(py, item)?)?;
                }
                Ok(list.into_any().unbind())
            }
            ZooValue::Object(entries) => {
                let dict = PyDict::new(py);
                for (key, val) in entries {
                    dict.set_item(key, zoo_value_to_python(py, val)?)?;
                }
                Ok(dict.into_any().unbind())
            }
            ZooValue::PackedU8(v) => Ok(PyList::new(py, v.iter())?.into_any().unbind()),
            ZooValue::PackedU16(v) => Ok(PyList::new(py, v.iter())?.into_any().unbind()),
            ZooValue::PackedU32(v) => Ok(PyList::new(py, v.iter())?.into_any().unbind()),
            ZooValue::PackedU64(v) => Ok(PyList::new(py, v.iter())?.into_any().unbind()),
            ZooValue::PackedI8(v) => Ok(PyList::new(py, v.iter())?.into_any().unbind()),
            ZooValue::PackedI16(v) => Ok(PyList::new(py, v.iter())?.into_any().unbind()),
            ZooValue::PackedI32(v) => Ok(PyList::new(py, v.iter())?.into_any().unbind()),
            ZooValue::PackedI64(v) => Ok(PyList::new(py, v.iter())?.into_any().unbind()),
            ZooValue::PackedF32(v) => Ok(PyList::new(py, v.iter())?.into_any().unbind()),
            ZooValue::PackedF64(v) => Ok(PyList::new(py, v.iter())?.into_any().unbind()),
        }
    }

    fn python_to_value(py: Python<'_>, obj: &PyObject) -> PyResult<ZooValue> {
        if obj.is_none(py) {
            return Ok(ZooValue::Null);
        }

        let bound = obj.bind(py);

        if let Ok(v) = bound.downcast::<PyBool>() {
            return Ok(ZooValue::Bool(v.is_true()));
        }

        if let Ok(v) = obj.extract::<i64>(py) {
            return Ok(ZooValue::I64(v));
        }

        if let Ok(v) = obj.extract::<f64>(py) {
            return Ok(ZooValue::F64(v));
        }

        if let Ok(v) = obj.extract::<String>(py) {
            return Ok(ZooValue::String(v));
        }

        if let Ok(list) = bound.downcast::<PyList>() {
            let items: PyResult<Vec<ZooValue>> = list
                .iter()
                .map(|item| python_to_value(py, &item.unbind()))
                .collect();
            return Ok(ZooValue::Array(items?));
        }

        if let Ok(v) = bound.downcast::<PyBytes>() {
            return Ok(ZooValue::Binary(v.as_bytes().to_vec()));
        }

        if let Ok(dict) = bound.downcast::<PyDict>() {
            let entries: PyResult<Vec<(String, ZooValue)>> = dict
                .iter()
                .map(|(k, v)| {
                    let key = k.extract::<String>()?;
                    let val = python_to_value(py, &v.unbind())?;
                    Ok((key, val))
                })
                .collect();
            return Ok(ZooValue::Object(entries?));
        }

        macro_rules! try_downcast_packed {
            ($($py_type:ty => $zoo_variant:ident),* $(,)?) => {
                $(
                    if let Ok(v) = bound.downcast::<$py_type>() {
                        return Ok(ZooValue::$zoo_variant(v.borrow().0.clone()));
                    }
                )*
            }
        }

        try_downcast_packed!(
            PyPackedU8 => PackedU8,
            PyPackedU16 => PackedU16,
            PyPackedU32 => PackedU32,
            PyPackedU64 => PackedU64,
            PyPackedI8 => PackedI8,
            PyPackedI16 => PackedI16,
            PyPackedI32 => PackedI32,
            PyPackedI64 => PackedI64,
            PyPackedF32 => PackedF32,
            PyPackedF64 => PackedF64,
        );

        Err(PyValueError::new_err(format!(
            "Cannot convert Python object to ZooValue: {:?}",
            bound.get_type().name()
        )))
    }

    #[pyclass(name = "ZooBigList")]
    struct PyBigList {
        inner: Option<BigListBuilder>,
    }

    #[pymethods]
    impl PyBigList {
        #[new]
        fn new(page_size: usize) -> Self {
            Self {
                inner: Some(BigListBuilder::new(page_size)),
            }
        }

        fn append(
            &mut self,
            writer: &mut PyZooWriter,
            item: PyObject,
            py: Python<'_>,
        ) -> PyResult<()> {
            let builder = self
                .inner
                .as_mut()
                .ok_or_else(|| PyRuntimeError::new_err("BigList already finished"))?;

            let zoo_value = python_to_value(py, &item)?;
            let inner_writer = writer
                .inner
                .as_mut()
                .ok_or_else(|| PyRuntimeError::new_err("Writer closed"))?;

            let offset = inner_writer.write_value(&zoo_value)?;

            Ok(builder.append(inner_writer, offset)?)
        }

        fn finish(&mut self, writer: &mut PyZooWriter) -> PyResult<u64> {
            let builder = self
                .inner
                .take()
                .ok_or_else(|| PyRuntimeError::new_err("BigList already finished"))?;
            let inner_writer = writer
                .inner
                .as_mut()
                .ok_or_else(|| PyRuntimeError::new_err("Writer closed"))?;
            Ok(builder.finish(inner_writer)?)
        }

        #[getter]
        fn length(&self) -> PyResult<u64> {
            let builder = self
                .inner
                .as_ref()
                .ok_or_else(|| PyRuntimeError::new_err("BigList already finished"))?;
            Ok(builder.length())
        }

        fn __len__(&self) -> PyResult<usize> {
            self.length().map(|l| l as usize)
        }
    }

    #[pyfunction]
    fn get_version() -> PyResult<String> {
        Ok(env!("CARGO_PKG_VERSION").to_string())
    }

    macro_rules! define_packed_structs {
        ($($name:ident($ty:ty)),* $(,)?) => {
            $(
                #[pyclass]
                struct $name(Vec<$ty>);

                #[pymethods]
                impl $name {
                    #[new]
                    fn new(values: Vec<$ty>) -> Self {
                        Self(values)
                    }
                }
            )*
        };
    }

    define_packed_structs!(
        PyPackedU8(u8),
        PyPackedU16(u16),
        PyPackedU32(u32),
        PyPackedU64(u64),
        PyPackedI8(i8),
        PyPackedI16(i16),
        PyPackedI32(i32),
        PyPackedI64(i64),
        PyPackedF32(f32),
        PyPackedF64(f64),
    );

    #[pymodule]
    fn zooparse_rust_core(m: &Bound<'_, PyModule>) -> PyResult<()> {
        m.add_function(wrap_pyfunction!(get_version, m)?)?;
        m.add_class::<PyZooReader>()?;
        m.add_class::<PyZooWriter>()?;

        macro_rules! register_packed {
            ($($name:ident),* $(,)?) => {
                $(
                    m.add_class::<$name>()?;
                )*
            };
        }

        register_packed!(
            PyPackedU8,
            PyPackedU16,
            PyPackedU32,
            PyPackedU64,
            PyPackedI8,
            PyPackedI16,
            PyPackedI32,
            PyPackedI64,
            PyPackedF32,
            PyPackedF64
        );
        m.add_class::<PyValueRefIter>()?;
        m.add_class::<PyBigList>()?;
        Ok(())
    }
}
