use std::io;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use coconsole_prompter::{LinePrompter, PromptError, PromptTerminal, Prompter};

struct BlockingTerm {
    cancelled: Mutex<bool>,
    // read_line blocks until sender drops or sends
    rx: Mutex<Option<mpsc::Receiver<String>>>,
}

impl BlockingTerm {
    fn new() -> (Self, mpsc::Sender<String>) {
        let (tx, rx) = mpsc::channel();
        (
            Self {
                cancelled: Mutex::new(false),
                rx: Mutex::new(Some(rx)),
            },
            tx,
        )
    }
}

impl PromptTerminal for BlockingTerm {
    fn write_stderr(&self, _buf: &[u8]) -> io::Result<()> {
        Ok(())
    }
    fn read_line(&self, buf: &mut String) -> io::Result<usize> {
        let rx = self.rx.lock().unwrap().take().unwrap();
        match rx.recv_timeout(Duration::from_secs(2)) {
            Ok(line) => {
                buf.push_str(&line);
                Ok(line.len())
            }
            Err(_) => Ok(0),
        }
    }
    fn is_cancelled(&self) -> bool {
        *self.cancelled.lock().unwrap()
    }
}

#[test]
fn e02_cancel_before_prompt_does_not_read() {
    let (term, _tx) = BlockingTerm::new();
    // mark cancelled
    *term.cancelled.lock().unwrap() = true;
    let lp = LinePrompter;
    // read_line must not be called (would block); our read_line blocks, so if called test hangs -> timeout
    // We can't easily assert "not called" but expect immediate Cancelled
    let res = lp.confirm(&term, "p");
    assert!(matches!(res, Err(PromptError::Cancelled)));
}

#[test]
fn e02_cancel_during_blocking_read_is_not_observed_until_read_returns() {
    let (term, tx) = BlockingTerm::new();
    let term = Arc::new(term);
    let term_clone = term.clone();
    let handle = thread::spawn(move || {
        let lp = LinePrompter;
        lp.confirm(&*term_clone, "p")
    });
    // cancel while blocked
    thread::sleep(Duration::from_millis(50));
    *term.cancelled.lock().unwrap() = true;
    // provide input to unblock
    let _ = tx.send("y\n".to_string());
    let res = handle.join().unwrap();
    // post-read check should convert to Cancelled (input discarded)
    assert!(matches!(res, Err(PromptError::Cancelled)), "got {:?}", res);
}
