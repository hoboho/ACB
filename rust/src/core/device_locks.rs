use crate::connectivity::AdbError;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Serializes bridge operations per device while allowing different devices to run concurrently.
#[derive(Debug, Clone, Default)]
pub struct DeviceLockManager {
    locks: Arc<Mutex<HashMap<String, Arc<Mutex<()>>>>>,
}

impl DeviceLockManager {
    pub fn run<T>(
        &self,
        serial: &str,
        operation: impl FnOnce() -> Result<T, AdbError>,
    ) -> Result<T, AdbError> {
        let lock = {
            let mut registry = self
                .locks
                .lock()
                .map_err(|_| AdbError("device lock registry is poisoned".into()))?;
            registry
                .entry(serial.to_owned())
                .or_insert_with(|| Arc::new(Mutex::new(())))
                .clone()
        };
        let _guard = lock
            .lock()
            .map_err(|_| AdbError(format!("device lock is poisoned: {serial}")))?;
        operation()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;
    use std::time::Duration;

    #[test]
    fn operations_on_same_device_are_serialized() {
        let locks = DeviceLockManager::default();
        let active = Arc::new(AtomicUsize::new(0));
        let peak = Arc::new(AtomicUsize::new(0));
        let mut workers = Vec::new();
        for _ in 0..8 {
            let locks = locks.clone();
            let active = active.clone();
            let peak = peak.clone();
            workers.push(thread::spawn(move || {
                locks
                    .run("device-A", || {
                        let now = active.fetch_add(1, Ordering::SeqCst) + 1;
                        peak.fetch_max(now, Ordering::SeqCst);
                        thread::sleep(Duration::from_millis(5));
                        active.fetch_sub(1, Ordering::SeqCst);
                        Ok(())
                    })
                    .unwrap();
            }));
        }
        for worker in workers {
            worker.join().unwrap();
        }
        assert_eq!(peak.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn different_devices_have_independent_locks() {
        let locks = DeviceLockManager::default();
        let active = Arc::new(AtomicUsize::new(0));
        let peak = Arc::new(AtomicUsize::new(0));
        let mut workers = Vec::new();
        for serial in ["device-A", "device-B"] {
            let locks = locks.clone();
            let active = active.clone();
            let peak = peak.clone();
            let serial = serial.to_owned();
            workers.push(thread::spawn(move || {
                locks
                    .run(&serial, || {
                        let now = active.fetch_add(1, Ordering::SeqCst) + 1;
                        peak.fetch_max(now, Ordering::SeqCst);
                        thread::sleep(Duration::from_millis(30));
                        active.fetch_sub(1, Ordering::SeqCst);
                        Ok(())
                    })
                    .unwrap();
            }));
        }
        for worker in workers {
            worker.join().unwrap();
        }
        assert_eq!(peak.load(Ordering::SeqCst), 2);
    }
}
