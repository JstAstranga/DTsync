#![allow(dead_code)]

use std::sync::Mutex;

pub static STORAGE_TEST_MUTEX: Mutex<()> = Mutex::new(());
pub static PLACEMENT_TEST_MUTEX: Mutex<()> = Mutex::new(());
