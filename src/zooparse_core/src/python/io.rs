use super::value::PyValueRef;
use crate::ZooReader;
use crate::ZooWriter;
use crate::error::ZooError;
use pyo3::exceptions::{PyIOError, PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};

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
pub struct PyZooReader {
    pub(crate) inner: Arc<RwLock<ZooReader>>,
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

    fn preload(&self) -> PyResult<()> {
        let reader = self
            .inner
            .read()
            .map_err(|_| PyRuntimeError::new_err("Poisoned lock"))?;
        reader.preload()?;
        Ok(())
    }
}

#[pyclass]
pub struct PyZooWriter {
    pub(crate) inner: Option<ZooWriter>,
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

        let offset = super::conversion::write_python_to_zoo(py, &value.into_bound(py), writer)?;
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

    fn write_array(&mut self, offsets: Vec<u64>) -> PyResult<u64> {
        let writer = self
            .inner
            .as_mut()
            .ok_or_else(|| PyRuntimeError::new_err("Writer already closed"))?;
        Ok(writer.write_array(&offsets)?)
    }

    fn write_array_offsets(&mut self, offsets: Vec<u64>) -> PyResult<u64> {
        self.write_array(offsets)
    }

    fn write_object(&mut self, entries: Vec<(u64, u64)>) -> PyResult<u64> {
        let writer = self
            .inner
            .as_mut()
            .ok_or_else(|| PyRuntimeError::new_err("Writer already closed"))?;
        Ok(writer.write_object(&entries)?)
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

    #[pyo3(signature = (value, level=3, min_size=1024))]
    fn write_compressed_string(
        &mut self,
        value: &str,
        level: i32,
        min_size: usize,
    ) -> PyResult<u64> {
        let writer = self
            .inner
            .as_mut()
            .ok_or_else(|| PyRuntimeError::new_err("Writer already closed"))?;
        Ok(writer.write_compressed_string(value, level, min_size)?)
    }

    #[pyo3(signature = (value, level=3, min_size=1024))]
    fn write_compressed_binary(
        &mut self,
        value: &[u8],
        level: i32,
        min_size: usize,
    ) -> PyResult<u64> {
        let writer = self
            .inner
            .as_mut()
            .ok_or_else(|| PyRuntimeError::new_err("Writer already closed"))?;
        Ok(writer.write_compressed_binary(value, level, min_size)?)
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
