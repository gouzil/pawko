//! Manual-entry calculation in cents; no account data or UI is involved.
/// Divide the amount remaining after a fixed deduction using integer weights.
/// Largest remainders receive leftover cents in input order on ties.
pub fn split(total: u64, fixed: u64, weights: &[u64]) -> Option<Vec<u64>> {
    let remaining = total.checked_sub(fixed)?;
    let sum: u128 = weights.iter().map(|&w| u128::from(w)).sum();
    if sum == 0 { return None; }
    let mut shares = Vec::with_capacity(weights.len());
    let mut remainders = Vec::with_capacity(weights.len());
    let mut assigned = 0u64;
    for (index, &weight) in weights.iter().enumerate() {
        let product = u128::from(remaining) * u128::from(weight);
        let share = (product / sum) as u64;
        shares.push(share);
        assigned += share;
        remainders.push((product % sum, index));
    }
    remainders.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    for &(_, index) in remainders.iter().take((remaining - assigned) as usize) {
        shares[index] += 1;
    }
    Some(shares)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn half_child_and_drag_preserve_cents() {
        assert_eq!(split(30000, 0, &[2, 2, 1]), Some(vec![12000, 12000, 6000]));
        let adjusted = split(30000, 0, &[3, 2, 1]).unwrap();
        assert_eq!(adjusted.iter().sum::<u64>(), 30000);
        assert_eq!(split(100, 0, &[1, 1, 1]), Some(vec![34, 33, 33]));
        assert_eq!(split(100, 101, &[1]), None);
        assert_eq!(split(100, 0, &[0, 0]), None);
    }
}
