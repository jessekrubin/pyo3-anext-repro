use futures::channel::oneshot;
use pyo3::prelude::*;
use std::{sync::atomic::Ordering, thread, time::Duration};

fn handle_windows(test: &str) -> String {
    let set_event_loop_policy = r#"
    import asyncio, sys
    if sys.platform == "win32":
        asyncio.set_event_loop_policy(asyncio.WindowsSelectorEventLoopPolicy())
    "#;
    pyo3::impl_::unindent::unindent(set_event_loop_policy) + &pyo3::impl_::unindent::unindent(test)
}

#[pyfunction]
async fn sleep(seconds: f64) -> usize {
    let (tx, rx) = oneshot::channel();
    thread::spawn(move || {
        thread::sleep(Duration::from_secs_f64(seconds));
        tx.send(42).unwrap();
    });
    rx.await.unwrap()
}

#[pyclass]
struct AsyncRange {
    count: std::sync::atomic::AtomicUsize,
    max: usize,
}

#[pymethods]
impl AsyncRange {
    #[new]
    fn new(max: usize) -> Self {
        Self {
            count: std::sync::atomic::AtomicUsize::new(0),
            max,
        }
    }

    fn __aiter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    async fn __anext__(&self) -> Option<usize> {
        let current = self.count.fetch_add(1, Ordering::SeqCst);
        if current < self.max {
            // simulate async work
            sleep(0.001).await;
            Some(current + 1)
        } else {
            None
        }
    }
}

#[test]
fn async_anext() {
    Python::attach(|py| {
        let test = r#"
async def main():
    results = [value async for value in AsyncRange(3)]
    assert results == [1, 2, 3]
asyncio.run(main())
"#;
        let globals = pyo3::types::PyDict::new(py);
        globals
            .set_item("AsyncRange", py.get_type::<AsyncRange>())
            .unwrap();
        py.run(
            &std::ffi::CString::new(pyo3::impl_::unindent::unindent(&handle_windows(test))).unwrap(),
            Some(&globals),
            None,
        )
        .unwrap();
    });
}
