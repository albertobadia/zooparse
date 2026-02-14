use crate::core::ValueRef;
use crate::core::ZooType;
use crate::core::ZooValue;
use crate::python::io::PyZooReader;
use crate::python::value::{
    PyPackedF32, PyPackedF64, PyPackedI8, PyPackedI16, PyPackedI32, PyPackedI64, PyPackedU8,
    PyPackedU16, PyPackedU32, PyPackedU64, PySmallArray, PyValueRef,
};
use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyList, PyString};

pub fn zoo_value_to_python(py: Python<'_>, value: ZooValue) -> PyResult<Py<PyAny>> {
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

pub fn write_python_to_zoo(
    py: Python<'_>,
    obj: &Bound<'_, PyAny>,
    writer: &mut crate::ZooWriter,
) -> PyResult<u64> {
    write_python_to_zoo_with_depth(py, obj, writer, 0)
}

fn write_python_to_zoo_with_depth(
    py: Python<'_>,
    obj: &Bound<'_, PyAny>,
    writer: &mut crate::ZooWriter,
    depth: u8,
) -> PyResult<u64> {
    if depth == crate::constants::MAX_NESTING_DEPTH {
        return Err(PyRuntimeError::new_err(format!(
            "Max nesting depth exceeded: {}",
            depth
        )));
    }

    if obj.is_none() {
        return Ok(writer.write_null());
    }

    if let Ok(v) = obj.cast::<PyValueRef>() {
        return write_python_to_zoo_with_depth(
            py,
            &v.borrow().to_python(py)?.into_bound(py),
            writer,
            depth,
        );
    }

    if let Ok(b) = obj.cast::<pyo3::types::PyBool>() {
        return Ok(writer.write_bool(b.extract::<bool>()?));
    }

    if let Ok(i) = obj.extract::<i64>() {
        return Ok(writer.write_i64(i));
    }

    if let Ok(f) = obj.extract::<f64>() {
        return Ok(writer.write_f64(f));
    }

    if let Ok(s) = obj.cast::<PyString>() {
        return Ok(writer.write_string(s.to_str()?)?);
    }

    if let Ok(b) = obj.cast::<PyBytes>() {
        return Ok(writer.write_binary(b.as_bytes())?);
    }

    if let Ok(list) = obj.cast::<PyList>() {
        let mut builder = crate::BigListBuilder::new(1024);
        for item in list.iter() {
            let offset = write_python_to_zoo_with_depth(py, &item, writer, depth + 1)?;
            builder.append(writer, offset)?;
        }
        let (biglist_offset, item_offsets) = builder.finish_with_flat_index(writer)?;
        if !item_offsets.is_empty() {
            writer.write_flat_index(&item_offsets)?;
        }
        return Ok(biglist_offset);
    }

    if let Ok(dict) = obj.cast::<PyDict>() {
        let mut entries = Vec::new();
        let mut keys: Vec<Bound<'_, PyString>> = Vec::new();
        for key in dict.keys() {
            keys.push(key.cast_into::<PyString>()?);
        }
        keys.sort_by(|a, b| a.to_str().unwrap().cmp(b.to_str().unwrap()));

        for key in keys {
            let val = dict.get_item(&key)?.unwrap();
            let key_off = writer.write_string(key.to_str()?)?;
            let val_off = write_python_to_zoo_with_depth(py, &val, writer, depth + 1)?;
            entries.push((key_off, val_off));
        }
        return Ok(writer.write_object(&entries)?);
    }

    if let Ok(small) = obj.cast::<PySmallArray>() {
        let mut offsets = Vec::new();
        for item in small.borrow().0.iter() {
            offsets.push(write_python_to_zoo_with_depth(
                py,
                item.bind(py),
                writer,
                depth + 1,
            )?);
        }
        return Ok(writer.write_array(&offsets)?);
    }

    macro_rules! try_write_packed {
        ($($py_type:ty => $writer_method:ident),* $(,)?) => {
            $(
                if let Ok(v) = obj.cast::<$py_type>() {
                    return Ok(writer.$writer_method(&v.borrow().0)?);
                }
            )*
        }
    }

    try_write_packed!(
        PyPackedU8 => write_packed_u8,
        PyPackedU16 => write_packed_u16,
        PyPackedU16 => write_packed_u16,
        PyPackedU32 => write_packed_u32,
        PyPackedU64 => write_packed_u64,
        PyPackedI8 => write_packed_i8,
        PyPackedI16 => write_packed_i16,
        PyPackedI32 => write_packed_i32,
        PyPackedI64 => write_packed_i64,
        PyPackedF32 => write_packed_f32,
        PyPackedF64 => write_packed_f64,
    );

    let class_name = obj.get_type().name()?;
    if class_name == "CompressedValue" {
        let value: Bound<'_, PyAny> = obj.getattr("value")?;
        let level: i32 = obj.getattr("level")?.extract()?;
        let min_size: usize = obj.getattr("min_size")?.extract()?;

        if let Ok(s) = value.cast::<PyString>() {
            return Ok(writer.write_compressed_string(s.to_str()?, level, min_size)?);
        } else if let Ok(b) = value.cast::<PyBytes>() {
            return Ok(writer.write_compressed_binary(b.as_bytes(), level, min_size)?);
        } else {
            return write_python_to_zoo_with_depth(py, &value, writer, depth);
        }
    }

    Err(PyValueError::new_err(format!(
        "Cannot convert Python object to Zoo: {}",
        obj.get_type().name()?
    )))
}

pub(crate) fn direct_value_ref_to_python(
    py: Python<'_>,
    reader_py: Py<PyZooReader>,
    value_ref: ValueRef<'_>,
    tag: ZooType,
) -> PyResult<Py<PyAny>> {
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
            let offset = value_ref.offset();
            if let Some(py_str) = reader_py
                .borrow(py)
                .py_string_cache
                .get_entry(&offset, |v| v.clone_ref(py))
            {
                return Ok(py_str);
            }

            let s = value_ref.as_str_unchecked()?;
            let py_str = PyString::new(py, s).into_any().unbind();
            reader_py
                .borrow(py)
                .py_string_cache
                .put(offset, py_str.clone_ref(py));
            Ok(py_str)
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
    reader_py: Py<PyZooReader>,
    value_ref: ValueRef<'_>,
) -> PyResult<Py<PyAny>> {
    let tag = value_ref.tag()?;
    extract_value_with_tag(py, reader_py, value_ref, tag)
}

pub(crate) fn extract_value_with_tag(
    py: Python<'_>,
    reader_py: Py<PyZooReader>,
    value_ref: ValueRef<'_>,
    tag: ZooType,
) -> PyResult<Py<PyAny>> {
    if tag.is_primitive() || tag == ZooType::String || tag == ZooType::Binary {
        return direct_value_ref_to_python(py, reader_py, value_ref, tag);
    }

    if tag.is_compressed() {
        let py_ref = PyValueRef {
            reader: reader_py,
            offset: value_ref.offset(),
        };
        return py_ref.to_python_with_tag(py, Some(tag));
    }

    let py_ref = PyValueRef {
        reader: reader_py,
        offset: value_ref.offset(),
    };
    Ok(py_ref.into_pyobject(py)?.into_any().unbind())
}
