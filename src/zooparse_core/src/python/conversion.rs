use super::value::{
    PyPackedF32, PyPackedF64, PyPackedI8, PyPackedI16, PyPackedI32, PyPackedI64, PyPackedU8,
    PyPackedU16, PyPackedU32, PyPackedU64, PySmallArray, PyValueRef,
};
use crate::ValueRef;
use crate::ZooReader;
use crate::ZooType;
use crate::ZooValue;
use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyList, PyString};
use std::sync::{Arc, RwLock};

pub fn zoo_value_to_python(py: Python<'_>, value: ZooValue) -> PyResult<PyObject> {
    match value {
        ZooValue::Null => Ok(py.None()),
        ZooValue::Bool(v) => Ok(v.into_pyobject(py)?.to_owned().into_any().unbind()),
        ZooValue::U8(v) => Ok(v.into_pyobject(py)?.to_owned().into_any().unbind()),
        ZooValue::U16(v) => Ok(v.into_pyobject(py)?.to_owned().into_any().unbind()),
        ZooValue::U32(v) => Ok(v.into_pyobject(py)?.to_owned().into_any().unbind()),
        ZooValue::U64(v) => Ok(v.into_pyobject(py)?.to_owned().into_any().unbind()),
        ZooValue::I8(v) => Ok(v.into_pyobject(py)?.to_owned().into_any().unbind()),
        ZooValue::I16(v) => Ok(v.into_pyobject(py)?.to_owned().into_any().unbind()),
        ZooValue::I32(v) => Ok(v.into_pyobject(py)?.to_owned().into_any().unbind()),
        ZooValue::I64(v) => Ok(v.into_pyobject(py)?.to_owned().into_any().unbind()),
        ZooValue::F32(v) => Ok(v.into_pyobject(py)?.to_owned().into_any().unbind()),
        ZooValue::F64(v) => Ok(v.into_pyobject(py)?.to_owned().into_any().unbind()),
        ZooValue::String(v) => Ok(PyString::new(py, &v).into_any().unbind()),
        ZooValue::Binary(v) => Ok(PyBytes::new(py, &v).into_any().unbind()),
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
        ZooValue::PackedU8(v) => Ok(PyList::new(py, v)?.into_any().unbind()),
        ZooValue::PackedU16(v) => Ok(PyList::new(py, v)?.into_any().unbind()),
        ZooValue::PackedU32(v) => Ok(PyList::new(py, v)?.into_any().unbind()),
        ZooValue::PackedU64(v) => Ok(PyList::new(py, v)?.into_any().unbind()),
        ZooValue::PackedI8(v) => Ok(PyList::new(py, v)?.into_any().unbind()),
        ZooValue::PackedI16(v) => Ok(PyList::new(py, v)?.into_any().unbind()),
        ZooValue::PackedI32(v) => Ok(PyList::new(py, v)?.into_any().unbind()),
        ZooValue::PackedI64(v) => Ok(PyList::new(py, v)?.into_any().unbind()),
        ZooValue::PackedF32(v) => Ok(PyList::new(py, v)?.into_any().unbind()),
        ZooValue::PackedF64(v) => Ok(PyList::new(py, v)?.into_any().unbind()),
        ZooValue::CompressedString(v, _, _) => Ok(PyString::new(py, &v).into_any().unbind()),
        ZooValue::CompressedBinary(v, _, _) => Ok(PyBytes::new(py, &v).into_any().unbind()),
        ZooValue::BigList(_) => Err(PyRuntimeError::new_err(
            "BigList cannot be materialized to Python - use lazy access via ValueRef",
        )),
    }
}

pub fn python_to_value(py: Python<'_>, obj: &PyObject) -> PyResult<ZooValue> {
    if obj.is_none(py) {
        return Ok(ZooValue::Null);
    }

    let bound = obj.bind(py);

    if let Ok(v) = bound.downcast::<PyValueRef>() {
        return python_to_value(py, &v.borrow().to_python(py)?);
    }

    if bound.is_instance_of::<pyo3::types::PyBool>() {
        return Ok(ZooValue::Bool(bound.extract::<bool>()?));
    }

    if bound.is_instance_of::<pyo3::types::PyInt>() {
        return Ok(ZooValue::I64(bound.extract::<i64>()?));
    }

    if bound.is_instance_of::<pyo3::types::PyFloat>() {
        return Ok(ZooValue::F64(bound.extract::<f64>()?));
    }

    if bound.is_instance_of::<PyString>() {
        return Ok(ZooValue::String(bound.extract::<String>()?));
    }

    if let Ok(list) = bound.downcast::<PyList>() {
        let items: PyResult<Vec<ZooValue>> = list
            .iter()
            .map(|item| python_to_value(py, &item.unbind()))
            .collect();
        return Ok(ZooValue::BigList(items?));
    }

    if let Ok(small) = bound.downcast::<PySmallArray>() {
        let items: PyResult<Vec<ZooValue>> = small
            .borrow()
            .0
            .iter()
            .map(|item: &PyObject| python_to_value(py, item))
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

    let class_name = bound.get_type().name()?;
    if class_name == "CompressedValue" {
        let value: PyObject = bound.getattr("value")?.unbind();
        let level: i32 = bound.getattr("level")?.extract()?;
        let min_size: usize = bound.getattr("min_size")?.extract()?;

        let inner_bound = value.bind(py);
        if let Ok(s) = inner_bound.downcast::<PyString>() {
            let s_str = s.to_str()?;
            if s_str.len() >= min_size {
                return Ok(ZooValue::CompressedString(
                    s_str.to_string(),
                    level,
                    min_size,
                ));
            } else {
                return Ok(ZooValue::String(s_str.to_string()));
            }
        } else if let Ok(b) = inner_bound.downcast::<PyBytes>() {
            let b_bytes = b.as_bytes();
            if b_bytes.len() >= min_size {
                return Ok(ZooValue::CompressedBinary(
                    b_bytes.to_vec(),
                    level,
                    min_size,
                ));
            } else {
                return Ok(ZooValue::Binary(b_bytes.to_vec()));
            }
        } else {
            return python_to_value(py, &value);
        }
    }

    Err(PyValueError::new_err(format!(
        "Cannot convert Python object to ZooValue: {:?}",
        bound.get_type().name()
    )))
}

pub(crate) fn direct_value_ref_to_python(
    py: Python<'_>,
    value_ref: ValueRef<'_>,
    tag: ZooType,
) -> PyResult<PyObject> {
    match tag {
        ZooType::Null => Ok(py.None()),
        ZooType::Bool => Ok(value_ref
            .as_bool_unchecked()
            .into_pyobject(py)?
            .to_owned()
            .into_any()
            .unbind()),
        ZooType::U8 => Ok(value_ref
            .as_u8_unchecked()
            .into_pyobject(py)?
            .to_owned()
            .into_any()
            .unbind()),
        ZooType::U16 => Ok(value_ref
            .as_u16_unchecked()
            .into_pyobject(py)?
            .to_owned()
            .into_any()
            .unbind()),
        ZooType::U32 => Ok(value_ref
            .as_u32_unchecked()
            .into_pyobject(py)?
            .to_owned()
            .into_any()
            .unbind()),
        ZooType::U64 => Ok(value_ref
            .as_u64_unchecked()
            .into_pyobject(py)?
            .to_owned()
            .into_any()
            .unbind()),
        ZooType::I8 => Ok(value_ref
            .as_i8_unchecked()
            .into_pyobject(py)?
            .to_owned()
            .into_any()
            .unbind()),
        ZooType::I16 => Ok(value_ref
            .as_i16_unchecked()
            .into_pyobject(py)?
            .to_owned()
            .into_any()
            .unbind()),
        ZooType::I32 => Ok(value_ref
            .as_i32_unchecked()
            .into_pyobject(py)?
            .to_owned()
            .into_any()
            .unbind()),
        ZooType::I64 => Ok(value_ref
            .as_i64_unchecked()
            .into_pyobject(py)?
            .to_owned()
            .into_any()
            .unbind()),
        ZooType::F32 => Ok(value_ref
            .as_f32_unchecked()
            .into_pyobject(py)?
            .to_owned()
            .into_any()
            .unbind()),
        ZooType::F64 => Ok(value_ref
            .as_f64_unchecked()
            .into_pyobject(py)?
            .to_owned()
            .into_any()
            .unbind()),
        ZooType::String => {
            let s = value_ref.as_str_unchecked()?;
            Ok(PyString::new(py, s).into_any().unbind())
        }
        ZooType::Binary => {
            let b = value_ref.as_binary_unchecked()?;
            Ok(PyBytes::new(py, b).into_any().unbind())
        }
        _ => Err(PyRuntimeError::new_err(format!(
            "Internal error: direct extraction not implemented for {:?}",
            tag
        ))),
    }
}

pub fn extract_value(
    py: Python<'_>,
    reader_handle: Arc<RwLock<ZooReader>>,
    value_ref: ValueRef<'_>,
) -> PyResult<PyObject> {
    let tag = value_ref.tag()?;
    extract_value_with_tag(py, reader_handle, value_ref, tag)
}

pub(crate) fn extract_value_with_tag(
    py: Python<'_>,
    reader_handle: Arc<RwLock<ZooReader>>,
    value_ref: ValueRef<'_>,
    tag: ZooType,
) -> PyResult<PyObject> {
    if tag.is_primitive() || tag == ZooType::String || tag == ZooType::Binary {
        return direct_value_ref_to_python(py, value_ref, tag);
    }

    if tag.is_compressed() {
        let py_ref = PyValueRef {
            reader: reader_handle,
            offset: value_ref.offset(),
        };
        return py_ref.to_python_with_tag(py, Some(tag));
    }

    let py_ref = PyValueRef {
        reader: reader_handle,
        offset: value_ref.offset(),
    };
    Ok(py_ref.into_pyobject(py)?.into_any().unbind())
}
