pub mod biglist;
pub mod conversion;
pub mod io;
pub mod value;

use self::biglist::PyBigList;
use self::io::{PyZooReader, PyZooWriter};
use self::value::types::{
    PyPackedF32, PyPackedF64, PyPackedI8, PyPackedI16, PyPackedI32, PyPackedI64, PyPackedU8,
    PyPackedU16, PyPackedU32, PyPackedU64, PySmallArray, PyValueRefIter,
};
use pyo3::prelude::*;

#[pyfunction]
pub fn get_version() -> PyResult<String> {
    Ok(env!("CARGO_PKG_VERSION").to_string())
}

#[pymodule]
pub fn zooparse_rust_core(m: &Bound<'_, PyModule>) -> PyResult<()> {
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
    m.add_class::<PySmallArray>()?;
    Ok(())
}
