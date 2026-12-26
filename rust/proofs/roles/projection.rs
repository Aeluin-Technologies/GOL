//! Abstract preservation within one authenticated owner revision.
//! See README.md for the Rust correspondence and excluded obligations.

use vstd::prelude::*;

verus! {

struct Row {
    role: int,
    ordinal: int,
    target: int,
    revision: int,
}

spec fn matches(a: Row, b: Row) -> bool {
    &&& a.role == b.role
    &&& a.ordinal == b.ordinal
    &&& a.target == b.target
    &&& a.revision == b.revision
}

proof fn checked_projection(owner: Seq<Row>, candidate: Seq<Row>, i: int, j: int)
    requires
        owner.len() == candidate.len(),
        0 <= i < j < owner.len(),
        forall |k: int| 0 <= k < owner.len() ==>
            matches(#[trigger] owner[k], candidate[k]),
        owner[i].role != owner[j].role || owner[i].ordinal != owner[j].ordinal,
        owner[i].target == owner[j].target ==> owner[i].revision == owner[j].revision,
    ensures
        candidate[i].role != candidate[j].role || candidate[i].ordinal != candidate[j].ordinal,
        candidate[i].target == candidate[j].target ==> candidate[i].revision == candidate[j].revision,
{
    assert(matches(owner[i], candidate[i]));
    assert(matches(owner[j], candidate[j]));
}

}

fn main() {}
