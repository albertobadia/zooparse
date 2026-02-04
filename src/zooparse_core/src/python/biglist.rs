use super::conversion::python_to_value;
use super::io::PyZooWriter;
use crate::BigListBuilder;
use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;

#[pyclass(name = "ZooBigList")]
pub struct PyBigList {
    pub(crate) inner: Option<BigListBuilder>,
}

#[pymethods]
impl PyBigList {
    #[new]
    fn new(page_size: usize) -> Self {
        Self {
            inner: Some(BigListBuilder::new(page_size)),
        }
    }

    fn append(&mut self, writer: &mut PyZooWriter, item: PyObject, py: Python<'_>) -> PyResult<()> {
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

    fn append_offset(&mut self, writer: &mut PyZooWriter, offset: u64) -> PyResult<()> {
        let builder = self
            .inner
            .as_mut()
            .ok_or_else(|| PyRuntimeError::new_err("BigList already finished"))?;

        let inner_writer = writer
            .inner
            .as_mut()
            .ok_or_else(|| PyRuntimeError::new_err("Writer closed"))?;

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
