use crate::python::conversion::{extract_value, zoo_value_to_python};
use crate::python::io::PyZooReader;
use crate::{ValueRef, ZooType};
use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use pyo3::types::PyString;
use std::ffi::CString;
use std::os::raw::{c_char, c_int, c_void};

#[derive(Clone, Copy, PartialEq)]
pub enum IterType {
    Keys,
    Values,
    Items,
}

#[pyclass]
pub struct PyValueRefIter {
    pub(crate) reader: Py<PyZooReader>,
    pub(crate) offset: u64,
    pub(crate) length: u64,
    pub(crate) index: u64,
    pub(crate) start: u64,
    pub(crate) step: i64,
    pub(crate) tag: ZooType,
    pub(crate) iter_type: IterType,
    pub(crate) biglist_stack: Vec<(u64, usize, usize)>,
    pub(crate) biglist_total_height: u8,
}

impl PyValueRefIter {
    pub fn new(
        reader: Py<PyZooReader>,
        offset: u64,
        length: u64,
        tag: ZooType,
        iter_type: IterType,
    ) -> Self {
        Self {
            reader,
            offset,
            length,
            index: 0,
            start: 0,
            step: 1,
            tag,
            iter_type,
            biglist_stack: Vec::new(),
            biglist_total_height: 0,
        }
    }

    pub fn with_range(
        reader: Py<PyZooReader>,
        offset: u64,
        length: u64,
        start: u64,
        step: i64,
        tag: ZooType,
        iter_type: IterType,
    ) -> Self {
        Self {
            reader,
            offset,
            length,
            index: 0,
            start,
            step,
            tag,
            iter_type,
            biglist_stack: Vec::new(),
            biglist_total_height: 0,
        }
    }
}

#[pymethods]
impl PyValueRefIter {
    fn __next__(&mut self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        if self.index >= self.length {
            return Ok(None);
        }

        let real_idx = (self.start as i64 + self.index as i64 * self.step) as usize;
        let reader_py = self.reader.borrow(py);
        let reader = &*reader_py.inner;
        let value_ref = ValueRef::new(reader, self.offset);

        let item = match self.tag {
            ZooType::Array => {
                let item_off = self.read_u64_at(py, self.offset + 16 + (real_idx as u64 * 8))?;
                let item_ref = ValueRef::new(reader, item_off);
                extract_value(py, self.reader.clone_ref(py), item_ref)?
            }
            ZooType::BigList => {
                if self.step == 1 && self.start == 0 {
                    // Optimized traversal: O(N) instead of O(N log N)
                    if self.index == 0 {
                        let (_ps, height, _len, root_off) = value_ref
                            .biglist_meta()
                            .map_err(|e| PyRuntimeError::new_err(e.to_string()))?;
                        self.biglist_total_height = height;
                        Self::descend_static(reader, &mut self.biglist_stack, root_off, height)?;
                    }

                    let item_off = Self::next_static(
                        reader,
                        &mut self.biglist_stack,
                        self.index,
                        self.length,
                        self.biglist_total_height,
                    )?;
                    let item_ref = ValueRef::new(reader, item_off);
                    extract_value(py, self.reader.clone_ref(py), item_ref)?
                } else {
                    let item_ref = value_ref
                        .biglist_get(real_idx as u64)
                        .map_err(|e| PyRuntimeError::new_err(e.to_string()))?;
                    extract_value(py, self.reader.clone_ref(py), item_ref)?
                }
            }
            ZooType::Object => match self.iter_type {
                IterType::Keys => {
                    let (key, _) = value_ref.object_get_entry_at(self.index as usize)?;
                    PyString::new(py, key).into_any().unbind()
                }
                IterType::Values => {
                    let (_, val_ref) = value_ref.object_get_entry_at(self.index as usize)?;
                    extract_value(py, self.reader.clone_ref(py), val_ref)?
                }
                IterType::Items => {
                    let (key, val_ref) = value_ref.object_get_entry_at(self.index as usize)?;
                    let key_py = PyString::new(py, key).into_any();
                    let val_py = extract_value(py, self.reader.clone_ref(py), val_ref)?;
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

impl PyValueRefIter {
    fn read_u64_at(&self, py: Python<'_>, offset: u64) -> crate::error::Result<u64> {
        let reader_py = self.reader.borrow(py);
        let reader = &*reader_py.inner;
        let bytes = reader.bytes();
        if offset + 8 > bytes.len() as u64 {
            return Err(crate::error::ZooError::OffsetOutOfBounds(
                offset + 8,
                bytes.len() as u64,
            ));
        }
        let buf = &bytes[offset as usize..offset as usize + 8];
        Ok(u64::from_le_bytes(buf.try_into().unwrap()))
    }

    fn descend_static(
        reader: &crate::ZooReader,
        stack: &mut Vec<(u64, usize, usize)>,
        mut offset: u64,
        mut height: u8,
    ) -> PyResult<()> {
        loop {
            let node_ref = ValueRef::new(reader, offset);
            let len = node_ref
                .array_len()
                .map_err(|e| PyRuntimeError::new_err(e.to_string()))?;
            stack.push((offset, 0, len));
            if height == 0 {
                break;
            }
            offset = node_ref
                .read_u64_at(offset + 16)
                .map_err(|e| PyRuntimeError::new_err(e.to_string()))?;
            height -= 1;
        }
        Ok(())
    }

    fn next_static(
        reader: &crate::ZooReader,
        stack: &mut Vec<(u64, usize, usize)>,
        cur_idx: u64,
        total_len: u64,
        total_h: u8,
    ) -> PyResult<u64> {
        let (node_off, idx, len) = stack
            .last_mut()
            .ok_or_else(|| PyRuntimeError::new_err("Stack empty"))?;
        let node_ref = ValueRef::new(reader, *node_off);
        let item_off = node_ref
            .read_u64_at(*node_off + 16 + (*idx as u64 * 8))
            .map_err(|e| PyRuntimeError::new_err(e.to_string()))?;
        *idx += 1;

        if *idx >= *len && cur_idx + 1 < total_len {
            stack.pop();
            while let Some((p_off, p_idx, p_len)) = stack.last_mut() {
                *p_idx += 1;
                if *p_idx < *p_len {
                    let parent_node = ValueRef::new(reader, *p_off);
                    let child_off = parent_node
                        .read_u64_at(*p_off + 16 + (*p_idx as u64 * 8))
                        .map_err(|e| PyRuntimeError::new_err(e.to_string()))?;
                    let h = total_h - (stack.len() as u8 - 1);
                    Self::descend_static(reader, stack, child_off, h - 1)?;
                    break;
                } else {
                    stack.pop();
                }
            }
        }
        Ok(item_off)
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
pub struct PySmallArray(pub(crate) Vec<Py<PyAny>>);

#[pymethods]
impl PySmallArray {
    #[new]
    fn new(values: Vec<Py<PyAny>>) -> Self {
        Self(values)
    }
}

#[pyclass]
pub struct PyZooSlice {
    pub(crate) reader: Py<PyZooReader>,
    pub(crate) offset: u64,
    pub(crate) tag: ZooType,
    pub(crate) start: usize,
    pub(crate) stop: usize,
    pub(crate) step: isize,
    pub(crate) slice_len: usize,
}

#[pymethods]
impl PyZooSlice {
    fn __len__(&self) -> usize {
        self.slice_len
    }

    fn __getitem__(&self, py: Python<'_>, index: isize) -> PyResult<Py<PyAny>> {
        let idx = if index < 0 {
            let i = self.slice_len as isize + index;
            if i < 0 {
                return Err(pyo3::exceptions::PyIndexError::new_err(
                    "index out of range",
                ));
            }
            i as usize
        } else {
            if index as usize >= self.slice_len {
                return Err(pyo3::exceptions::PyIndexError::new_err(
                    "index out of range",
                ));
            }
            index as usize
        };

        let real_idx = (self.start as isize + idx as isize * self.step) as usize;
        let reader_py = self.reader.borrow(py);
        let reader = &*reader_py.inner;
        let value_ref = ValueRef::new(reader, self.offset);

        let item = match self.tag {
            ZooType::Array => {
                let item_ref = value_ref.array_get(real_idx)?;
                extract_value(py, self.reader.clone_ref(py), item_ref)?
            }
            ZooType::BigList => {
                let item_ref = value_ref.biglist_get(real_idx as u64)?;
                extract_value(py, self.reader.clone_ref(py), item_ref)?
            }
            _ if self.tag.is_packed() => {
                let val = value_ref.packed_get(real_idx)?;
                zoo_value_to_python(py, val)?
            }
            _ => return Err(PyRuntimeError::new_err("Slice not supported for this type")),
        };
        Ok(item)
    }

    fn __iter__(slf: PyRef<'_, Self>, py: Python<'_>) -> PyValueRefIter {
        PyValueRefIter::with_range(
            slf.reader.clone_ref(py),
            slf.offset,
            slf.slice_len as u64,
            slf.start as u64,
            slf.step as i64,
            slf.tag,
            IterType::Values,
        )
    }

    fn __repr__(&self) -> String {
        format!(
            "ZooSlice(type={:?}, len={}, range={}:{}:{})",
            self.tag, self.slice_len, self.start, self.stop, self.step
        )
    }

    unsafe fn __getbuffer__(
        slf: PyRef<'_, Self>,
        view: *mut pyo3::ffi::Py_buffer,
        flags: c_int,
    ) -> PyResult<()> {
        let py = slf.py();

        let (item_size, format, data_ptr) = {
            if !slf.tag.is_packed() {
                return Err(PyRuntimeError::new_err(
                    "Buffer protocol only supported for Packed array slices",
                ));
            }

            let (item_size, format) = match slf.tag {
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

            let start_pos = (slf.offset + 16 + (slf.start as u64 * item_size as u64)) as usize;
            let reader_py = slf.reader.borrow(py);
            let reader = &*reader_py.inner;
            let ptr = unsafe { reader.bytes().as_ptr().add(start_pos) };
            (item_size, format, ptr)
        };

        if view.is_null() {
            return Err(PyRuntimeError::new_err("View is null"));
        }

        unsafe {
            (*view).buf = data_ptr as *mut c_void;
            (*view).len = (slf.slice_len * item_size) as isize;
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
                let data = Box::new([slf.slice_len as isize, slf.step * item_size as isize]);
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
            (*view).obj = obj.as_ptr();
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
