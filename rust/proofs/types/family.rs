//! Abstract preservation checks for the local immutable read protocol.
use vstd::prelude::*;

verus! {

spec fn meet(lo: int, hi: int, a: int, b: int, x: int) -> bool {
    (if lo > a { lo } else { a }) <= x <= (if hi < b { hi } else { b })
}

proof fn interval_read(lo: int, hi: int, a: int, b: int, c: int, d: int, x: int)
    requires
        meet(lo, hi, a, b, x),
        c <= (if lo > a { lo } else { a }),
        (if hi < b { hi } else { b }) <= d,
    ensures
        lo <= x <= hi && a <= x <= b,
        c <= x <= d,
{
}

proof fn closed_tag(source: Set<int>, target: Set<int>, tag: int)
    requires
        source.contains(tag),
        source.subset_of(target),
    ensures
        target.contains(tag),
{
}

proof fn branch_guard(branch: Set<int>, joint: Set<int>, history: Set<int>, guard: int)
    requires
        branch.contains(guard),
        branch.subset_of(joint),
        joint.subset_of(history),
    ensures
        history.contains(guard),
{
}

}

fn main() {}
