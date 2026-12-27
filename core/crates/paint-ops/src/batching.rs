//! Bound temporary work without imposing a limit on the complete operation.

/// Plan a nonempty prefix, halving temporary work until it fits. `None` at one
/// item asks the caller to stream that item instead. Planning must not publish.
pub fn plan_batch<T, P, E>(
    items: &[T],
    preferred: usize,
    mut plan: impl FnMut(&[T]) -> Result<Option<P>, E>,
) -> Result<(usize, Option<P>), E> {
    if items.is_empty() {
        return Ok((0, None));
    }
    let mut count = items.len().min(preferred.max(1));
    loop {
        let result = plan(&items[..count])?;
        if result.is_some() || count == 1 {
            return Ok((count, result));
        }
        count = count.div_ceil(2);
    }
}

#[cfg(test)]
#[path = "tests/batching_tests.rs"]
mod tests;
