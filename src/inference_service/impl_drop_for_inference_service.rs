use super::*;

impl Drop for InferenceService {
    fn drop(&mut self) {
        let (closed, _) = mpsc::sync_channel(1);
        self.commands = closed;
        if let Some(worker) = self.worker.lock().unwrap().take() {
            let _ = worker.join();
        }
    }
}
