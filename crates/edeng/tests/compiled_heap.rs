//! A compiled list keeps its own bytes on the heap, and nothing per entry.
//! It is alone in this binary, which the heap profiler counts whole.

mod big_list;

use std::error::Error;

#[global_allocator]
static HEAP: dhat::Alloc = dhat::Alloc;

/// The blocks and bytes that a loaded engine of `count` words keeps, and the
/// length of its compiled list.
fn kept(count: usize) -> Result<(usize, usize, usize), Box<dyn Error>> {
    let bytes = big_list::compile(&big_list::tsv(count))?;
    let before = dhat::HeapStats::get();
    let (engine, _) = big_list::load(&bytes)?;
    let after = dhat::HeapStats::get();
    drop(engine);
    let blocks = after.curr_blocks - before.curr_blocks;
    Ok((blocks, after.curr_bytes - before.curr_bytes, bytes.len()))
}

#[test]
fn the_heap_grows_by_the_file_alone() -> Result<(), Box<dyn Error>> {
    let _profiler = dhat::Profiler::builder().testing().build();
    let (few_blocks, few_bytes, few_file) = kept(100)?;
    let (many_blocks, many_bytes, many_file) = kept(big_list::LARGE)?;
    assert_eq!(many_blocks, few_blocks);
    assert!(many_bytes - few_bytes <= many_file - few_file);
    Ok(())
}
