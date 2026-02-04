use crate::python::conversion::{extract_value, zoo_value_to_python};
use crate::{ValueRef, ZooReader, ZooType};
use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use pyo3::types::PyString;
use std::sync::{Arc, RwLock};

#[derive(Clone, Copy, PartialEq)]
pub enum IterType {
    Keys,
    Values,
    Items,
}

#[pyclass]
pub struct PyValueRefIter {
    pub(crate) reader: Arc<RwLock<ZooReader>>,
    pub(crate) offset: u64,
    pub(crate) index: u64,
    pub(crate) length: u64,
    pub(crate) tag: ZooType,
    pub(crate) iter_type: IterType,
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
            ZooType::Object => match self.iter_type {
                IterType::Keys => {
                    let (key, _) = value_ref.object_get_entry_at(self.index as usize)?;
                    PyString::new(py, key).into_any().unbind()
                }
                IterType::Values => {
                    let (_, val_ref) = value_ref.object_get_entry_at(self.index as usize)?;
                    extract_value(py, self.reader.clone(), val_ref)?
                }
                IterType::Items => {
                    let (key, val_ref) = value_ref.object_get_entry_at(self.index as usize)?;
                    let key_py = PyString::new(py, key).into_any();
                    let val_py = extract_value(py, self.reader.clone(), val_ref)?;
                    (key_py, val_py).into_pyobject(py)?.into_any().unbind()
                }
            },
            _ if self.tag.is_packed() => {
                let val = value_ref.packed_get(self.index as usize)?;
                zoo_value_to_python(py, val)?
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

macro_rules! define_packed_structs {
    ($($name:ident($ty:ty)),* $(,)?) => {
        $(
            #[pyclass]
            pub struct $name(pub(crate) Vec<$ty>);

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

#[pyclass(name = "SmallArray")]
pub struct PySmallArray(pub(crate) Vec<PyObject>);

#[pymethods]
impl PySmallArray {
    #[new]
    fn new(values: Vec<PyObject>) -> Self {
        Self(values)
    }
}
