use crate::python::conversion::{extract_value, zoo_value_to_python};
use crate::python::io::PyZooReader;
use crate::{ValueRef, ZooError, ZooType};
use pyo3::exceptions::{PyIndexError, PyKeyError, PyRuntimeError};
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyDict, PyList, PySlice};

pub(crate) mod types;

pub use self::types::{
    IterType, PyPackedF32, PyPackedF64, PyPackedI8, PyPackedI16, PyPackedI32, PyPackedI64,
    PyPackedU8, PyPackedU16, PyPackedU32, PyPackedU64, PySmallArray, PyValueRefIter, PyZooSlice,
};
use std::ffi::CString;
use std::os::raw::{c_char, c_int, c_void};

#[pyclass]
pub struct PyValueRef {
    pub(crate) reader: Py<PyZooReader>,
    pub(crate) offset: u64,
}

impl PyValueRef {
    pub(crate) fn to_python_with_tag(
        &self,
        py: Python<'_>,
        tag: Option<ZooType>,
    ) -> PyResult<PyObject> {
        let reader_py = self.reader.borrow(py);
        let reader = &*reader_py.inner;
        let value_ref = ValueRef::new(reader, self.offset);
        let zoo_value = if let Some(t) = tag {
            value_ref.convert_with_depth_tagged(0, t)?
        } else {
            value_ref.to_value()?
        };
        zoo_value_to_python(py, zoo_value)
    }
}

#[pymethods]
impl PyValueRef {
    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        let reader_py = self.reader.borrow(py);
        let reader = &*reader_py.inner;
        let value_ref = ValueRef::new(reader, self.offset);
        let tag = value_ref.tag()?;

        match tag {
            ZooType::Array => Ok(format!("<ZooArray len={}>", value_ref.array_len()?)),
            ZooType::Object => Ok(format!("<ZooObject len={}>", value_ref.object_len()?)),
            ZooType::BigList => {
                let (_, _, length, _) = value_ref.biglist_meta()?;
                Ok(format!("<ZooBigList len={}>", length))
            }
            _ if tag.is_packed() => Ok(format!(
                "<ZooPacked{:?} len={}>",
                tag,
                value_ref.packed_len()?
            )),
            _ => {
                let val = self.to_python(py)?;
                Ok(format!("<ZooRef {}>", val.bind(py).repr()?))
            }
        }
    }

    fn __str__(&self, py: Python<'_>) -> PyResult<String> {
        let reader_py = self.reader.borrow(py);
        let reader = &*reader_py.inner;
        let value_ref = ValueRef::new(reader, self.offset);
        let tag = value_ref.tag()?;

        match tag {
            ZooType::Array => Ok(format!("Array(len={})", value_ref.array_len()?)),
            ZooType::Object => Ok(format!("Object(len={})", value_ref.object_len()?)),
            ZooType::BigList => {
                let (_, _, length, _) = value_ref.biglist_meta()?;
                Ok(format!("BigList(len={})", length))
            }
            _ if tag.is_packed() => Ok(format!("{:?}(len={})", tag, value_ref.packed_len()?)),
            _ => {
                let val = self.to_python(py)?;
                Ok(val.bind(py).str()?.to_string())
            }
        }
    }

    #[getter]
    fn offset(&self) -> u64 {
        self.offset
    }

    fn __bool__(&self, py: Python<'_>) -> PyResult<bool> {
        let reader_py = self.reader.borrow(py);
        let reader = &*reader_py.inner;
        let value_ref = ValueRef::new(reader, self.offset);
        let tag = value_ref.tag()?;

        match tag {
            ZooType::Array => Ok(value_ref.array_len()? > 0),
            ZooType::Object => Ok(value_ref.object_len()? > 0),
            ZooType::BigList => {
                let (_, _, length, _) = value_ref.biglist_meta()?;
                Ok(length > 0)
            }
            _ if tag.is_packed() => Ok(value_ref.packed_len()? > 0),
            ZooType::Null => Ok(false),
            ZooType::Bool => Ok(value_ref.as_bool()?),
            _ => {
                let val = self.to_python(py)?;
                val.bind(py).is_truthy()
            }
        }
    }

    fn __int__(&self, py: Python<'_>) -> PyResult<PyObject> {
        let val = self.to_python(py)?;
        val.call_method0(py, "__int__")
    }

    fn __float__(&self, py: Python<'_>) -> PyResult<PyObject> {
        let val = self.to_python(py)?;
        val.call_method0(py, "__float__")
    }

    fn __bytes__(&self, py: Python<'_>) -> PyResult<PyObject> {
        let val = self.to_python(py)?;
        val.call_method0(py, "__bytes__")
    }

    fn __getattr__(&self, name: String, py: Python<'_>) -> PyResult<PyObject> {
        let val = self.to_python(py)?;
        val.getattr(py, name)
    }

    pub fn to_python(&self, py: Python<'_>) -> PyResult<PyObject> {
        self.to_python_with_tag(py, None)
    }

    fn __getitem__(&self, key: &Bound<'_, PyAny>, py: Python<'_>) -> PyResult<PyObject> {
        let reader_py = self.reader.borrow(py);
        let reader = &*reader_py.inner;
        let value_ref = ValueRef::new(reader, self.offset);
        let tag = value_ref.tag()?;

        if let Ok(slice) = key.downcast::<PySlice>() {
            let length = match tag {
                ZooType::Array => value_ref.array_len()?,
                _ if tag.is_packed() => value_ref.packed_len()?,
                ZooType::BigList => {
                    let (_, _, length, _) = value_ref.biglist_meta()?;
                    length as usize
                }
                _ => return Err(PyRuntimeError::new_err("Value is not sliceable")),
            };

            let indices = slice.indices(length as isize)?;
            let slice_len = if indices.step > 0 {
                (indices.stop.saturating_sub(indices.start) + indices.step - 1) / indices.step
            } else {
                (indices.stop.saturating_sub(indices.start) + indices.step + 1) / indices.step
            }
            .max(0) as usize;

            return Ok(PyZooSlice {
                reader: self.reader.clone_ref(py),
                offset: self.offset,
                tag,
                start: indices.start as usize,
                stop: indices.stop as usize,
                step: indices.step,
                slice_len,
            }
            .into_pyobject(py)?
            .into_any()
            .unbind());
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
                extract_value(py, self.reader.clone_ref(py), item_ref)
            }
            ZooType::Object => {
                let key_str = key
                    .extract::<String>()
                    .map_err(|_| PyKeyError::new_err("Object key must be a string"))?;
                match value_ref.object_get(&key_str)? {
                    Some(item_ref) => extract_value(py, self.reader.clone_ref(py), item_ref),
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
                zoo_value_to_python(py, val)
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
        let val = self.to_python(py)?;
        let bound = val.bind(py);
        bound.contains(key)
    }

    pub fn get_value_ref(&self, key: String, py: Python<'_>) -> PyResult<PyObject> {
        let reader_py = self.reader.borrow(py);
        let reader = &*reader_py.inner;
        let value_ref = ValueRef::new(reader, self.offset);
        if value_ref.tag()? != ZooType::Object {
            return Err(PyRuntimeError::new_err("Value is not an Object"));
        }

        match value_ref.object_get(&key)? {
            Some(item_ref) => {
                let py_ref = PyValueRef {
                    reader: self.reader.clone_ref(py),
                    offset: item_ref.offset(),
                };
                Ok(py_ref.into_pyobject(py)?.into_any().unbind())
            }
            None => Err(PyKeyError::new_err(key)),
        }
    }

    #[pyo3(signature = (key, default=None))]
    fn get(&self, key: String, default: Option<PyObject>, py: Python<'_>) -> PyResult<PyObject> {
        let reader_py = self.reader.borrow(py);
        let reader = &*reader_py.inner;
        let value_ref = ValueRef::new(reader, self.offset);
        if value_ref.tag()? != ZooType::Object {
            return Err(PyRuntimeError::new_err("Value is not an Object"));
        }

        match value_ref.object_get(&key)? {
            Some(item_ref) => extract_value(py, self.reader.clone_ref(py), item_ref),
            None => Ok(default.unwrap_or_else(|| py.None())),
        }
    }

    fn items(&self, py: Python<'_>) -> PyResult<PyObject> {
        let reader_py = self.reader.borrow(py);
        let reader = &*reader_py.inner;
        let value_ref = ValueRef::new(reader, self.offset);
        let tag = value_ref.tag()?;
        if tag != ZooType::Object {
            return Err(PyRuntimeError::new_err("Value is not an Object"));
        }

        let length = value_ref.object_len()? as u64;
        Ok(PyValueRefIter::new(
            self.reader.clone_ref(py),
            self.offset,
            length,
            tag,
            IterType::Items,
        )
        .into_pyobject(py)?
        .into_any()
        .unbind())
    }

    fn values(&self, py: Python<'_>) -> PyResult<PyObject> {
        let reader_py = self.reader.borrow(py);
        let reader = &*reader_py.inner;
        let value_ref = ValueRef::new(reader, self.offset);
        let tag = value_ref.tag()?;
        if tag != ZooType::Object {
            return Err(PyRuntimeError::new_err("Value is not an Object"));
        }

        let length = value_ref.object_len()? as u64;
        Ok(PyValueRefIter::new(
            self.reader.clone_ref(py),
            self.offset,
            length,
            tag,
            IterType::Values,
        )
        .into_pyobject(py)?
        .into_any()
        .unbind())
    }

    fn __len__(&self, py: Python<'_>) -> PyResult<usize> {
        let reader_py = self.reader.borrow(py);
        let reader = &*reader_py.inner;
        let value_ref = ValueRef::new(reader, self.offset);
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

    fn is_array(&self, py: Python<'_>) -> PyResult<bool> {
        let reader_py = self.reader.borrow(py);
        let reader = &*reader_py.inner;
        let value_ref = ValueRef::new(reader, self.offset);
        let tag = value_ref.tag()?;
        Ok(tag == ZooType::Array || tag.is_packed())
    }

    fn is_object(&self, py: Python<'_>) -> PyResult<bool> {
        let reader_py = self.reader.borrow(py);
        let reader = &*reader_py.inner;
        let value_ref = ValueRef::new(reader, self.offset);
        Ok(value_ref.tag()? == ZooType::Object)
    }

    fn is_biglist(&self, py: Python<'_>) -> PyResult<bool> {
        let reader_py = self.reader.borrow(py);
        let reader = &*reader_py.inner;
        let value_ref = ValueRef::new(reader, self.offset);
        Ok(value_ref.tag()? == ZooType::BigList)
    }

    fn biglist_meta(&self, py: Python<'_>) -> PyResult<PyObject> {
        let reader_py = self.reader.borrow(py);
        let reader = &*reader_py.inner;
        let value_ref = ValueRef::new(reader, self.offset);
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
        let reader_ptr = self.reader.borrow(py);
        let reader = &*reader_ptr.inner;
        let value_ref = ValueRef::new(reader, self.offset);
        let item_ref = value_ref.biglist_get(index)?;
        extract_value(py, self.reader.clone_ref(py), item_ref)
    }

    fn warm_up(&self, py: Python<'_>) -> PyResult<()> {
        let reader_py = self.reader.borrow(py);
        let reader = &*reader_py.inner;
        let value_ref = ValueRef::new(reader, self.offset);
        let tag = value_ref.tag()?;
        if tag == ZooType::BigList {
            value_ref.biglist_warm_up()?;
        }
        Ok(())
    }

    fn keys(&self, py: Python<'_>) -> PyResult<PyObject> {
        let reader_py = self.reader.borrow(py);
        let reader = &*reader_py.inner;
        let value_ref = ValueRef::new(reader, self.offset);
        let tag = value_ref.tag()?;
        if tag != ZooType::Object {
            return Err(PyRuntimeError::new_err("Value is not an Object"));
        }

        let length = value_ref.object_len()? as u64;
        Ok(PyValueRefIter::new(
            self.reader.clone_ref(py),
            self.offset,
            length,
            tag,
            IterType::Keys,
        )
        .into_pyobject(py)?
        .into_any()
        .unbind())
    }

    fn __iter__(&self, py: Python<'_>) -> PyResult<PyObject> {
        let reader_py = self.reader.borrow(py);
        let reader = &*reader_py.inner;
        let value_ref = ValueRef::new(reader, self.offset);
        let tag = value_ref.tag()?;

        match tag {
            ZooType::Array => {
                let length = value_ref.array_len()? as u64;
                Ok(PyValueRefIter::new(
                    self.reader.clone_ref(py),
                    self.offset,
                    length,
                    tag,
                    IterType::Values,
                )
                .into_pyobject(py)?
                .into_any()
                .unbind())
            }
            ZooType::BigList => {
                let length = value_ref.biglist_meta()?.2;
                Ok(PyValueRefIter::new(
                    self.reader.clone_ref(py),
                    self.offset,
                    length,
                    tag,
                    IterType::Values,
                )
                .into_pyobject(py)?
                .into_any()
                .unbind())
            }
            _ if tag.is_packed() => {
                let length = value_ref.packed_len()? as u64;
                Ok(PyValueRefIter::new(
                    self.reader.clone_ref(py),
                    self.offset,
                    length,
                    tag,
                    IterType::Values,
                )
                .into_pyobject(py)?
                .into_any()
                .unbind())
            }
            ZooType::Object => {
                let length = value_ref.object_len()? as u64;
                Ok(PyValueRefIter::new(
                    self.reader.clone_ref(py),
                    self.offset,
                    length,
                    tag,
                    IterType::Keys,
                )
                .into_pyobject(py)?
                .into_any()
                .unbind())
            }
            _ => {
                let val = self.to_python(py)?;
                Ok(val.call_method0(py, "__iter__")?)
            }
        }
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>, py: Python<'_>) -> PyResult<bool> {
        let reader_py = self.reader.borrow(py);
        let reader = &*reader_py.inner;
        let value_ref = ValueRef::new(reader, self.offset);
        let tag = value_ref.tag()?;

        if tag.is_primitive()
            || tag == ZooType::String
            || tag == ZooType::Binary
            || tag.is_compressed()
        {
            let self_val = self.to_python(py)?;
            return self_val.bind(py).eq(other);
        }

        if (tag == ZooType::Array || tag == ZooType::BigList) && other.downcast::<PyList>().is_ok()
        {
            let other_list = other.downcast::<PyList>().unwrap();
            let self_len = if tag == ZooType::Array {
                value_ref.array_len()? as u64
            } else {
                value_ref.biglist_meta()?.2
            };

            if self_len != other_list.len() as u64 {
                return Ok(false);
            }

            for i in 0..self_len {
                let item_self = if tag == ZooType::Array {
                    extract_value(
                        py,
                        self.reader.clone_ref(py),
                        value_ref.array_get(i as usize)?,
                    )?
                } else {
                    extract_value(py, self.reader.clone_ref(py), value_ref.biglist_get(i)?)?
                };
                let item_other = other_list.get_item(i as usize)?;
                if !item_self.bind(py).eq(item_other)? {
                    return Ok(false);
                }
            }
            return Ok(true);
        }

        if tag.is_packed() && other.downcast::<PyList>().is_ok() {
            let other_list = other.downcast::<PyList>().unwrap();
            let self_len = value_ref.packed_len()?;
            if self_len != other_list.len() {
                return Ok(false);
            }
            for i in 0..self_len {
                let item_self = zoo_value_to_python(py, value_ref.packed_get(i)?)?;
                let item_other = other_list.get_item(i)?;
                if !item_self.bind(py).eq(item_other)? {
                    return Ok(false);
                }
            }
            return Ok(true);
        }

        if tag == ZooType::Object && other.downcast::<PyDict>().is_ok() {
            let other_dict = other.downcast::<PyDict>().unwrap();
            let self_len = value_ref.object_len()?;
            if self_len != other_dict.len() {
                return Ok(false);
            }

            for i in 0..self_len {
                let (key, item_ref) = value_ref.object_get_entry_at(i)?;
                let item_self = extract_value(py, self.reader.clone_ref(py), item_ref)?;
                let item_other = match other_dict.get_item(key)? {
                    Some(val) => val,
                    None => return Ok(false),
                };
                if !item_self.bind(py).eq(item_other)? {
                    return Ok(false);
                }
            }
            return Ok(true);
        }

        Ok(false)
    }

    unsafe fn __getbuffer__(
        slf: PyRef<'_, Self>,
        view: *mut pyo3::ffi::Py_buffer,
        flags: c_int,
    ) -> PyResult<()> {
        let py = slf.py();

        let (data_ptr, item_count, item_size, format) = {
            let reader_py = slf.reader.borrow(py);
            let reader = &*reader_py.inner;
            let value_ref = ValueRef::new(reader, slf.offset);
            let tag = value_ref.tag()?;

            match tag {
                ZooType::Binary => {
                    let bytes = value_ref.as_binary()?;
                    (bytes.as_ptr(), bytes.len(), 1usize, "B")
                }
                _ if tag.is_packed() => {
                    let start = (slf.offset + 16) as usize;
                    let len = value_ref.packed_len_unchecked();
                    let ptr = unsafe { reader.bytes().as_ptr().add(start) };
                    let (size, fmt) = match tag {
                        ZooType::PackedU8 => (1, "B"),
                        ZooType::PackedU16 => (2, "H"),
                        ZooType::PackedU32 => (4, "I"),
                        ZooType::PackedU64 => (8, "Q"),
                        ZooType::PackedI8 => (1, "b"),
                        ZooType::PackedI16 => (2, "h"),
                        ZooType::PackedI32 => (4, "i"),
                        ZooType::PackedI64 => (8, "q"),
                        ZooType::PackedF32 => (4, "f"),
                        ZooType::PackedF64 => (8, "d"),
                        _ => unreachable!(),
                    };
                    (ptr, len, size, fmt)
                }
                _ => {
                    return Err(PyRuntimeError::new_err(
                        "Buffer protocol only supported for Binary and Packed arrays",
                    ));
                }
            }
        };

        if view.is_null() {
            return Err(PyRuntimeError::new_err("View is null"));
        }

        unsafe {
            (*view).buf = data_ptr as *mut c_void;
            (*view).len = (item_count * item_size) as isize;
            (*view).readonly = 1;
            (*view).itemsize = item_size as isize;

            if (flags & pyo3::ffi::PyBUF_FORMAT) == pyo3::ffi::PyBUF_FORMAT {
                let msg = CString::new(format).unwrap();
                (*view).format = msg.into_raw() as *mut c_char;
            } else {
                (*view).format = std::ptr::null_mut();
            }

            if (flags & pyo3::ffi::PyBUF_ND) == pyo3::ffi::PyBUF_ND {
                (*view).ndim = 1;

                // Single allocation for shape and strides.
                let data = Box::new([item_count as isize, item_size as isize]);
                let data_ptr = Box::into_raw(data) as *mut isize;

                (*view).shape = data_ptr;
                if (flags & pyo3::ffi::PyBUF_STRIDES) == pyo3::ffi::PyBUF_STRIDES {
                    (*view).strides = data_ptr.add(1);
                } else {
                    (*view).strides = std::ptr::null_mut();
                }
                (*view).internal = data_ptr as *mut c_void;
            } else {
                (*view).ndim = 0;
                (*view).shape = std::ptr::null_mut();
                (*view).strides = std::ptr::null_mut();
                (*view).internal = std::ptr::null_mut();
            }

            (*view).suboffsets = std::ptr::null_mut();

            let obj = slf.into_pyobject(py)?;
            (*view).obj = pyo3::Bound::as_ptr(&obj.into_any());
            pyo3::ffi::Py_XINCREF((*view).obj);
        }

        Ok(())
    }

    unsafe fn __releasebuffer__(&self, view: *mut pyo3::ffi::Py_buffer) {
        if !view.is_null() {
            unsafe {
                if !(*view).format.is_null() {
                    let _ = CString::from_raw((*view).format);
                }
                if !(*view).internal.is_null() {
                    let _ = Box::from_raw((*view).internal as *mut [isize; 2]);
                }
            }
        }
    }
}
