//! Spreading what is missing of a target over workouts.

/// A workout that takes some of it.
#[derive(Clone, Copy)]
pub(crate) struct Part {
    /// Its usual size.
    pub usual: u32,
    /// The size it has already and never goes below, instead of half its usual one.
    pub least: Option<u32>,
    /// Between half and one and a half times its usual size. One without limits, at most one of
    /// all, takes what the others leave.
    pub is_limited: bool,
    /// The most one without limits takes.
    pub most: Option<u32>,
}

/// One and a half times the usual size, in a multiple of `step`.
pub(crate) fn highest(usual: i64, step: i64) -> i64 {
    3 * usual / (2 * step) * step
}

/// The new sizes, which add up to `total` as near as the limits allow: in proportion to the usual
/// ones and in multiples of `step`. One too small for a multiple within its limits keeps its size.
pub(crate) fn spread(total: u32, parts: &[Part], step: u32) -> Vec<u32> {
    let again = |total, parts: &[Part]| spread(total, parts, step);
    let (total, step) = (i64::from(total), i64::from(step));
    let usual: i64 = parts.iter().map(|part| i64::from(part.usual)).sum();
    if usual == 0 {
        return parts.iter().map(|part| part.usual).collect();
    }
    // Whole numbers keep it exact: a size is `exact / whole`.
    let whole = 2 * usual;
    let factor = (2 * total).clamp(usual, 3 * usual);
    let exact = |part: &Part| i64::from(part.usual) * factor;
    let limits = |part: &Part| {
        let usual = i64::from(part.usual);
        let half = (usual + 2 * step - 1) / (2 * step) * step;
        let low = part.least.map_or(half, i64::from);
        let high = highest(usual, step);
        if low <= high {
            (low, high)
        } else {
            (usual, usual)
        }
    };

    // All are rounded down first. Those that lost most then get a step more until the sum fits, or
    // those furthest above their share a step less if limits made it too much.
    let mut sizes: Vec<i64> = parts
        .iter()
        .map(|part| {
            let (low, high) = limits(part);
            let size = exact(part) / (whole * step) * step;
            if part.is_limited {
                size.clamp(low, high)
            } else {
                0
            }
        })
        .collect();
    let limited = || parts.iter().enumerate().filter(|(_, part)| part.is_limited);
    let mut missing = limited()
        .map(|(index, part)| exact(part) - sizes[index] * whole)
        .sum::<i64>();
    while 2 * missing >= step * whole {
        let growing = limited().filter(|(index, part)| sizes[*index] + step <= limits(part).1);
        let next = growing.min_by_key(|(index, part)| sizes[*index] * whole - exact(part));
        let Some((index, _)) = next else { break };
        sizes[index] += step;
        missing -= step * whole;
    }
    while 2 * missing < -step * whole {
        let shrinking = limited().filter(|(index, part)| sizes[*index] - step >= limits(part).0);
        let next = shrinking.min_by_key(|(index, part)| exact(part) - sizes[*index] * whole);
        let Some((index, _)) = next else { break };
        sizes[index] -= step;
        missing += step * whole;
    }
    let left = (total - sizes.iter().sum::<i64>()).max(0);
    if let Some(open) = parts.iter().position(|part| !part.is_limited) {
        sizes[open] = (left + step / 2) / step * step;
        let most = parts[open].most.map(|most| i64::from(most) / step * step);
        if let Some(most) = most.filter(|most| *most < sizes[open]) {
            // The others take what they can of the rest.
            let others: Vec<_> = parts
                .iter()
                .filter(|part| part.is_limited)
                .copied()
                .collect();
            let rest = u32::try_from(total - most).unwrap_or_default();
            let mut sizes = again(rest, &others);
            sizes.insert(open, u32::try_from(most).unwrap_or_default());
            return sizes;
        }
    }
    sizes
        .into_iter()
        .map(|size| u32::try_from(size).unwrap_or_default())
        .collect()
}
