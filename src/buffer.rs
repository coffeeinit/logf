//! Thread-local buffer pool. Mirrors Go's `sync.Pool` of `byteBuffer`
//! but is re-entrant safe (a nested call gets its own buffer).

use std::cell::RefCell;

const MAX_POOLED: usize = 8;

thread_local! {
    static POOL: RefCell<Vec<Vec<u8>>> = const { RefCell::new(Vec::new()) };
}

pub fn with<F: FnOnce(&mut Vec<u8>)>(f: F) {
    POOL.with(|cell| {
        let mut buf = cell.borrow_mut().pop().unwrap_or_default();
        buf.clear();
        f(&mut buf);
        let mut pool = cell.borrow_mut();
        if pool.len() < MAX_POOLED {
            pool.push(buf);
        }
    });
}