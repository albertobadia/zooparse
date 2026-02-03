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
    use pyo3::types::{PyBool, PyBytes, PyDict, PyList, PyString};
    use std::path::PathBuf;
    use std::sync::{Arc, RwLock};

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

        fn __getitem__(&self, key: PyObject, py: Python<'_>) -> PyResult<PyObject> {
            let reader = self
                .reader
                .read()
                .map_err(|_| PyRuntimeError::new_err("Poisoned lock"))?;
            let value_ref = ValueRef::new(&reader, self.offset);
            let tag = value_ref.tag()?;

            match tag {
                ZooType::Array => {
                    let index = key
                        .extract::<usize>(py)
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
                        .extract::<String>(py)
                        .map_err(|_| PyKeyError::new_err("Object key must be a string"))?;
                    match value_ref.object_get(&key_str)? {
                        Some(item_ref) => extract_value(py, self.reader.clone(), item_ref),
                        None => Err(PyKeyError::new_err(key_str)),
                    }
                }
                ZooType::PackedU8
                | ZooType::PackedU16
                | ZooType::PackedU32
                | ZooType::PackedU64
                | ZooType::PackedI8
                | ZooType::PackedI16
                | ZooType::PackedI32
                | ZooType::PackedI64
                | ZooType::PackedF32
                | ZooType::PackedF64 => {
                    let index = key
                        .extract::<usize>(py)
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
                        .extract::<u64>(py)
                        .map_err(|_| PyIndexError::new_err("BigList index must be an integer"))?;
                    self.biglist_get(index, py)
                }
                _ => Err(PyRuntimeError::new_err(
                    "Value is not a container (Array, Object, or BigList)",
                )),
            }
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

        fn __iter__(&self) -> PyResult<PyValueRefIter> {
            let reader = self
                .reader
                .read()
                .map_err(|_| PyRuntimeError::new_err("Poisoned lock"))?;
            let value_ref = ValueRef::new(&reader, self.offset);
            let tag = value_ref.tag()?;

            let length = match tag {
                ZooType::Array => value_ref.array_len()? as u64,
                ZooType::BigList => value_ref.biglist_meta()?.2,
                _ if tag.is_packed() => value_ref.packed_len()? as u64,
                _ => return Err(PyRuntimeError::new_err("Value is not iterable")),
            };

            Ok(PyValueRefIter {
                reader: self.reader.clone(),
                offset: self.offset,
                index: 0,
                length,
                tag,
            })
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
            ZooType::PackedU8 => Ok(PyList::new(
                py,
                value_ref.to_value()?.into_packed_u8().unwrap(),
            )?
            .into_any()
            .unbind()),
            ZooType::PackedU16 => Ok(PyList::new(
                py,
                value_ref.to_value()?.into_packed_u16().unwrap(),
            )?
            .into_any()
            .unbind()),
            ZooType::PackedU32 => Ok(PyList::new(
                py,
                value_ref.to_value()?.into_packed_u32().unwrap(),
            )?
            .into_any()
            .unbind()),
            ZooType::PackedU64 => Ok(PyList::new(
                py,
                value_ref.to_value()?.into_packed_u64().unwrap(),
            )?
            .into_any()
            .unbind()),
            ZooType::PackedI8 => Ok(PyList::new(
                py,
                value_ref.to_value()?.into_packed_i8().unwrap(),
            )?
            .into_any()
            .unbind()),
            ZooType::PackedI16 => Ok(PyList::new(
                py,
                value_ref.to_value()?.into_packed_i16().unwrap(),
            )?
            .into_any()
            .unbind()),
            ZooType::PackedI32 => Ok(PyList::new(
                py,
                value_ref.to_value()?.into_packed_i32().unwrap(),
            )?
            .into_any()
            .unbind()),
            ZooType::PackedI64 => Ok(PyList::new(
                py,
                value_ref.to_value()?.into_packed_i64().unwrap(),
            )?
            .into_any()
            .unbind()),
            ZooType::PackedF32 => Ok(PyList::new(
                py,
                value_ref.to_value()?.into_packed_f32().unwrap(),
            )?
            .into_any()
            .unbind()),
            ZooType::PackedF64 => Ok(PyList::new(
                py,
                value_ref.to_value()?.into_packed_f64().unwrap(),
            )?
            .into_any()
            .unbind()),
        }
    }

    #[pyclass]
    struct PyZooWriter {
        inner: Option<ZooWriter>,
    }

    #[pymethods]
    impl PyZooWriter {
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

        fn write_packed_u8(&mut self, values: Vec<u8>) -> PyResult<u64> {
            let writer = self
                .inner
                .as_mut()
                .ok_or_else(|| PyRuntimeError::new_err("Writer already closed"))?;
            Ok(writer.write_packed_u8(&values)?)
        }

        fn write_packed_u16(&mut self, values: Vec<u16>) -> PyResult<u64> {
            let writer = self
                .inner
                .as_mut()
                .ok_or_else(|| PyRuntimeError::new_err("Writer already closed"))?;
            Ok(writer.write_packed_u16(&values)?)
        }

        fn write_packed_u32(&mut self, values: Vec<u32>) -> PyResult<u64> {
            let writer = self
                .inner
                .as_mut()
                .ok_or_else(|| PyRuntimeError::new_err("Writer already closed"))?;
            Ok(writer.write_packed_u32(&values)?)
        }

        fn write_packed_u64(&mut self, values: Vec<u64>) -> PyResult<u64> {
            let writer = self
                .inner
                .as_mut()
                .ok_or_else(|| PyRuntimeError::new_err("Writer already closed"))?;
            Ok(writer.write_packed_u64(&values)?)
        }

        fn write_packed_i8(&mut self, values: Vec<i8>) -> PyResult<u64> {
            let writer = self
                .inner
                .as_mut()
                .ok_or_else(|| PyRuntimeError::new_err("Writer already closed"))?;
            Ok(writer.write_packed_i8(&values)?)
        }

        fn write_packed_i16(&mut self, values: Vec<i16>) -> PyResult<u64> {
            let writer = self
                .inner
                .as_mut()
                .ok_or_else(|| PyRuntimeError::new_err("Writer already closed"))?;
            Ok(writer.write_packed_i16(&values)?)
        }

        fn write_packed_i32(&mut self, values: Vec<i32>) -> PyResult<u64> {
            let writer = self
                .inner
                .as_mut()
                .ok_or_else(|| PyRuntimeError::new_err("Writer already closed"))?;
            Ok(writer.write_packed_i32(&values)?)
        }

        fn write_packed_i64(&mut self, values: Vec<i64>) -> PyResult<u64> {
            let writer = self
                .inner
                .as_mut()
                .ok_or_else(|| PyRuntimeError::new_err("Writer already closed"))?;
            Ok(writer.write_packed_i64(&values)?)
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

        fn write_packed_f32(&mut self, values: Vec<f32>) -> PyResult<u64> {
            let writer = self
                .inner
                .as_mut()
                .ok_or_else(|| PyRuntimeError::new_err("Writer already closed"))?;
            Ok(writer.write_packed_f32(&values)?)
        }

        fn write_packed_f64(&mut self, values: Vec<f64>) -> PyResult<u64> {
            let writer = self
                .inner
                .as_mut()
                .ok_or_else(|| PyRuntimeError::new_err("Writer already closed"))?;
            Ok(writer.write_packed_f64(&values)?)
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
    }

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

        // Packed Types
        if let Ok(v) = bound.downcast::<PyPackedU8>() {
            return Ok(ZooValue::PackedU8(v.borrow().0.clone()));
        }
        if let Ok(v) = bound.downcast::<PyPackedU16>() {
            return Ok(ZooValue::PackedU16(v.borrow().0.clone()));
        }
        if let Ok(v) = bound.downcast::<PyPackedU32>() {
            return Ok(ZooValue::PackedU32(v.borrow().0.clone()));
        }
        if let Ok(v) = bound.downcast::<PyPackedU64>() {
            return Ok(ZooValue::PackedU64(v.borrow().0.clone()));
        }
        if let Ok(v) = bound.downcast::<PyPackedI8>() {
            return Ok(ZooValue::PackedI8(v.borrow().0.clone()));
        }
        if let Ok(v) = bound.downcast::<PyPackedI16>() {
            return Ok(ZooValue::PackedI16(v.borrow().0.clone()));
        }
        if let Ok(v) = bound.downcast::<PyPackedI32>() {
            return Ok(ZooValue::PackedI32(v.borrow().0.clone()));
        }
        if let Ok(v) = bound.downcast::<PyPackedI64>() {
            return Ok(ZooValue::PackedI64(v.borrow().0.clone()));
        }
        if let Ok(v) = bound.downcast::<PyPackedF32>() {
            return Ok(ZooValue::PackedF32(v.borrow().0.clone()));
        }
        if let Ok(v) = bound.downcast::<PyPackedF64>() {
            return Ok(ZooValue::PackedF64(v.borrow().0.clone()));
        }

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

            // First write the item to get its offset
            let zoo_value = python_to_value(py, &item)?;
            let inner_writer = writer
                .inner
                .as_mut()
                .ok_or_else(|| PyRuntimeError::new_err("Writer closed"))?;

            let offset = inner_writer.write_value(&zoo_value)?;

            // Then add to builder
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

    #[pyclass]
    struct PyPackedU8(Vec<u8>);
    #[pyclass]
    struct PyPackedU16(Vec<u16>);
    #[pyclass]
    struct PyPackedU32(Vec<u32>);
    #[pyclass]
    struct PyPackedU64(Vec<u64>);
    #[pyclass]
    struct PyPackedI8(Vec<i8>);
    #[pyclass]
    struct PyPackedI16(Vec<i16>);
    #[pyclass]
    struct PyPackedI32(Vec<i32>);
    #[pyclass]
    struct PyPackedI64(Vec<i64>);
    #[pyclass]
    struct PyPackedF32(Vec<f32>);
    #[pyclass]
    struct PyPackedF64(Vec<f64>);

    #[pymethods]
    impl PyPackedU8 {
        #[new]
        fn new(values: Vec<u8>) -> Self {
            Self(values)
        }
    }
    #[pymethods]
    impl PyPackedU16 {
        #[new]
        fn new(values: Vec<u16>) -> Self {
            Self(values)
        }
    }
    #[pymethods]
    impl PyPackedU32 {
        #[new]
        fn new(values: Vec<u32>) -> Self {
            Self(values)
        }
    }
    #[pymethods]
    impl PyPackedU64 {
        #[new]
        fn new(values: Vec<u64>) -> Self {
            Self(values)
        }
    }
    #[pymethods]
    impl PyPackedI8 {
        #[new]
        fn new(values: Vec<i8>) -> Self {
            Self(values)
        }
    }
    #[pymethods]
    impl PyPackedI16 {
        #[new]
        fn new(values: Vec<i16>) -> Self {
            Self(values)
        }
    }
    #[pymethods]
    impl PyPackedI32 {
        #[new]
        fn new(values: Vec<i32>) -> Self {
            Self(values)
        }
    }
    #[pymethods]
    impl PyPackedI64 {
        #[new]
        fn new(values: Vec<i64>) -> Self {
            Self(values)
        }
    }
    #[pymethods]
    impl PyPackedF32 {
        #[new]
        fn new(values: Vec<f32>) -> Self {
            Self(values)
        }
    }
    #[pymethods]
    impl PyPackedF64 {
        #[new]
        fn new(values: Vec<f64>) -> Self {
            Self(values)
        }
    }

    #[pymodule]
    fn zooparse_rust_core(m: &Bound<'_, PyModule>) -> PyResult<()> {
        m.add_function(wrap_pyfunction!(get_version, m)?)?;
        m.add_class::<PyZooReader>()?;
        m.add_class::<PyZooWriter>()?;

        m.add_class::<PyPackedU8>()?;
        m.add_class::<PyPackedU16>()?;
        m.add_class::<PyPackedU32>()?;
        m.add_class::<PyPackedU64>()?;
        m.add_class::<PyPackedI8>()?;
        m.add_class::<PyPackedI16>()?;
        m.add_class::<PyPackedI32>()?;
        m.add_class::<PyPackedI64>()?;
        m.add_class::<PyPackedF32>()?;
        m.add_class::<PyPackedF64>()?;
        m.add_class::<PyValueRefIter>()?;
        m.add_class::<PyBigList>()?;
        Ok(())
    }
}
