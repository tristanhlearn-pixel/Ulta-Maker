//! A second engine, without a window, that draws thumbnails and previews. A shader that crashes the
//! graphics driver then costs a preview, not the user's session.
use crate::agent::mcp::Client;
use serde_json::Value;
use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, mpsc};

pub struct Job {
    pub id: String,
    pub op: &'static str,
    pub args: Value,
    pub urgent: bool,
}

type Queue = Arc<(Mutex<VecDeque<Job>>, Condvar)>;

pub struct Worker {
    queue: Queue,
    pub done: Mutex<mpsc::Receiver<(String, Value)>>,
}

impl Worker {
    pub fn new(root: &Path) -> Worker {
        let queue: Queue = Default::default();
        let (tx, rx) = mpsc::channel();
        let (q, root) = (queue.clone(), root.to_path_buf());
        std::thread::spawn(move || {
            let mut c = Client::new(&root);
            loop {
                let job = {
                    let mut l = q.0.lock().unwrap();
                    loop { match l.pop_front() { Some(j) => break j, None => l = q.1.wait(l).unwrap() } }
                };
                if job.op == "stop" || tx.send((job.id, c.call(job.op, job.args))).is_err() { return; }
            }
        });
        Worker { queue, done: Mutex::new(rx) }
    }

    /// Queues a job. A newer job with the same name replaces one that has not started.
    pub fn send(&self, j: Job) {
        let mut l = self.queue.0.lock().unwrap();
        l.retain(|o| o.id != j.id);
        if j.urgent { l.push_front(j) } else { l.push_back(j) }
        self.queue.1.notify_one();
    }

    /// Drops waiting jobs whose name starts with `prefix`.
    pub fn forget(&self, prefix: &str) {
        self.queue.0.lock().unwrap().retain(|j| !j.id.starts_with(prefix));
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.queue.0.lock().unwrap().clear();
        self.send(Job { id: String::new(), op: "stop", args: Value::Null, urgent: true });
    }
}
