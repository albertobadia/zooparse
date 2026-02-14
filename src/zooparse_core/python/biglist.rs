use super::io::PyZooWriter;
use crate::core::BigListBuilder;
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

    fn append(&mut self, writer: Py<PyAny>, item: Py<PyAny>, py: Python<'_>) -> PyResult<()> {
        let builder = self
            .inner
            .as_mut()
            .ok_or_else(|| PyRuntimeError::new_err("BigList already finished"))?;

        let mut writer_ref: PyRefMut<'_, PyZooWriter> = writer.extract(py)?;

        let inner_writer = writer_ref
            .inner
            .as_mut()
            .ok_or_else(|| PyRuntimeError::new_err("Writer closed"))?;

        let offset =
            super::conversion::write_python_to_zoo(py, &item.into_bound(py), inner_writer)?;

        Ok(builder.append(inner_writer, offset)?)
    }

    fn append_offset(&mut self, writer: Py<PyAny>, offset: u64, py: Python<'_>) -> PyResult<()> {
        let builder = self
            .inner
            .as_mut()
            .ok_or_else(|| PyRuntimeError::new_err("BigList already finished"))?;

        let mut writer_ref: PyRefMut<'_, PyZooWriter> = writer.extract(py)?;

        let inner_writer = writer_ref
            .inner
            .as_mut()
            .ok_or_else(|| PyRuntimeError::new_err("Writer closed"))?;

        Ok(builder.append(inner_writer, offset)?)
    }

    fn finish(&mut self, writer: Py<PyAny>, py: Python<'_>) -> PyResult<u64> {
        let builder = self
            .inner
            .take()
            .ok_or_else(|| PyRuntimeError::new_err("BigList already finished"))?;

        let mut writer_ref: PyRefMut<'_, PyZooWriter> = writer.extract(py)?;

        let inner_writer = writer_ref
            .inner
            .as_mut()
            .ok_or_else(|| PyRuntimeError::new_err("Writer closed"))?;
        Ok(builder.finish(inner_writer)?)
    }

    fn finish_with_flat_index(&mut self, writer: Py<PyAny>, py: Python<'_>) -> PyResult<u64> {
        let builder = self
            .inner
            .take()
            .ok_or_else(|| PyRuntimeError::new_err("BigList already finished"))?;

        let mut writer_ref: PyRefMut<'_, PyZooWriter> = writer.extract(py)?;

        let inner_writer = writer_ref
            .inner
            .as_mut()
            .ok_or_else(|| PyRuntimeError::new_err("Writer closed"))?;

        let (biglist_offset, item_offsets) = builder.finish_with_flat_index(inner_writer)?;

        if !item_offsets.is_empty() {
            inner_writer.write_flat_index(&item_offsets)?;
        }

        Ok(biglist_offset)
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
