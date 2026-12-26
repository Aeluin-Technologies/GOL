//! Verify the same executable scalar rules imported by the production gate.

use vstd::prelude::*;
use vstd::iset::ISet;

#[path = "../src/authorization/kernel.rs"]
mod kernel;

#[verus_verify]
#[verus_spec(result => ensures result)]
fn commutative(a: u8, b: u8) -> bool {
    let ab = kernel::join_level(a, b);
    let ba = kernel::join_level(b, a);
    ab == ba
}

#[verus_verify]
fn lattice_laws(a: u8, b: u8, c: u8) {
    let same = kernel::join_level(a, a);
    let ab = kernel::join_level(a, b);
    let bc = kernel::join_level(b, c);
    let left = kernel::join_level(ab, c);
    let right = kernel::join_level(a, bc);
    proof! { assert(same == a); assert(left == right); }
}

#[verus_verify]
fn independent_clearance_is_not_a_source(maximum: u8, destination: u8) {
    let low = kernel::read_level(0, 0, maximum);
    let allowed = kernel::write_level(0, destination);
    proof! { assert(low == Some(0)); assert(allowed); }
}

/// For a relation and its endpoint, even an independently authorized edge
/// cannot release an endpoint above the sink or with a revoked obligation.
#[verus_verify]
fn relation_disclosure(
    edge: u8,
    endpoint: u8,
    sink: u8,
    edge_relationship: bool,
    edge_policy: bool,
    endpoint_relationship: bool,
    endpoint_policy: bool,
) {
    let edge_flow = kernel::write_level(edge, sink);
    let endpoint_flow = kernel::write_level(endpoint, sink);
    let edge_ok =
        kernel::obligations(edge_relationship, edge_policy, edge_flow);
    let endpoint_ok = kernel::obligations(
        endpoint_relationship,
        endpoint_policy,
        endpoint_flow,
    );
    let joined = kernel::join_level(edge, endpoint);
    let release = edge_ok && endpoint_ok;
    proof! {
        assert(release ==> joined <= sink);
        assert(release ==> edge_relationship && endpoint_relationship);
        assert(release ==> edge_policy && endpoint_policy);
    }
}

fn main() {}

#[verus_verify]
fn level_bounds(a: u8, b: u8, candidate: u8) {
    let high = kernel::join_level(a, b);
    let low = kernel::meet_level(a, b);
    proof! {
        assert((high <= candidate) == (a <= candidate && b <= candidate));
        assert((candidate <= low) == (candidate <= a && candidate <= b));
    }
}

#[verus_verify]
fn scoped_observation(
    primary: bool, related: bool, owner: bool, revision: bool,
    other_owner: bool, other_revision: bool,
    relation: bool, contextual: bool, flow: bool,
) {
    let p = kernel::bound_resource(owner, primary, revision);
    let r = kernel::bound_resource(other_owner, related, other_revision);
    let grant = kernel::obligations(relation, contextual, flow);
    proof! {
        assert((p && r && grant) == (primary && related && owner && revision
            && other_owner && other_revision && relation && contextual && flow));
        assert((!primary || !related) ==> !(p && r && grant));
    }
}

#[verus_verify]
fn deterministic_write(
    state: &kernel::State, target: u8, c: bool, d: bool, p: bool,
    source_use: bool, target_use: bool,
) {
    let dimensions = kernel::preserves(c, d, p);
    let allowed = kernel::may_write_state(state, target, dimensions);
    let write = source_use && target_use && allowed;
    proof! {
        assert(write == (!state.poisoned && state.current <= state.maximum
            && state.current <= target && c && d && p && source_use && target_use));
        assert(state.current > target ==> !write);
    }
}

#[verus_verify]
fn read_then_release(
    initial: u8, maximum: u8, input: u8, sink: u8,
    read_dimensions: bool, write_dimensions: bool,
) {
    let candidate = kernel::new_state(initial, maximum);
    let release = match candidate {
        Some(mut state) => {
            let _observed = kernel::observe_state(&mut state, input, read_dimensions);
            kernel::may_write_state(&state, sink, write_dimensions)
        },
        None => false,
    };
    proof! {
        assert(release == (initial <= maximum && input <= maximum
            && initial <= sink && input <= sink && read_dimensions && write_dimensions));
    }
}

verus! {

// Each coordinate ranges over arbitrary names, including a fresh name
// for the unrestricted case. No finite enumeration is required here.
struct Label {
    level: u8,
    compartments: ISet<int>,
    destinations: ISet<int>,
    purposes: ISet<int>,
}

spec fn flows(a: Label, b: Label) -> bool {
    a.level <= b.level
    && a.compartments.subset_of(b.compartments)
    && b.destinations.subset_of(a.destinations)
    && b.purposes.subset_of(a.purposes)
}

spec fn join(a: Label, b: Label) -> Label {
    Label {
        level: if a.level >= b.level { a.level } else { b.level },
        compartments: a.compartments.union(b.compartments),
        destinations: a.destinations.intersect(b.destinations),
        purposes: a.purposes.intersect(b.purposes),
    }
}

spec fn meet(a: Label, b: Label) -> Label {
    Label {
        level: if a.level <= b.level { a.level } else { b.level },
        compartments: a.compartments.intersect(b.compartments),
        destinations: a.destinations.union(b.destinations),
        purposes: a.purposes.union(b.purposes),
    }
}

proof fn order(a: Label, b: Label, c: Label)
    ensures
        flows(a, a),
        flows(a, b) && flows(b, c) ==> flows(a, c),
        flows(a, b) && flows(b, a) ==> a == b,
{
    if flows(a, b) && flows(b, a) {
        assert(a.compartments =~= b.compartments);
        assert(a.destinations =~= b.destinations);
        assert(a.purposes =~= b.purposes);
    }
}

proof fn product_bounds(a: Label, b: Label, c: Label)
    ensures
        flows(a, join(a, b)), flows(b, join(a, b)),
        flows(meet(a, b), a), flows(meet(a, b), b),
        flows(join(a, b), c) == (flows(a, c) && flows(b, c)),
        flows(c, meet(a, b)) == (flows(c, a) && flows(c, b)),
{
    order(a, join(a,b), c);
    order(b, join(a,b), c);
    order(c, meet(a,b), a);
    order(c, meet(a,b), b);
}

proof fn observe_context(old: Label, input: Label, ceiling: Label, d: int, p: int)
    ensures
        flows(input, old) ==> join(old, input) == old,
        flows(old, ceiling) && flows(input, ceiling) ==> flows(join(old, input), ceiling),
        join(old, input).destinations.contains(d) ==
            (old.destinations.contains(d) && input.destinations.contains(d)),
        join(old, input).purposes.contains(p) ==
            (old.purposes.contains(p) && input.purposes.contains(p)),
{
    product_bounds(old, input, ceiling);
    product_bounds(old, input, old);
    order(old, join(old, input), old);
}

// An arbitrary tuple is an obligation, independent of how its route was
// discovered. All conjuncts must be valid in the same live authority set.
proof fn compose(a: Set<int>, b: Set<int>, live: Set<int>, revoked: int)
    ensures
        a.union(b).subset_of(live) == (a.subset_of(live) && b.subset_of(live)),
        a.contains(revoked) && !live.contains(revoked) ==> !a.union(b).subset_of(live),
        a.union(b) =~= b.union(a),
        a.union(a) =~= a,
        a.union(b).union(live) =~= a.union(b.union(live)),
{
}

spec fn expand(bindings: Map<int, int>, nodes: Map<int, Set<int>>, b: int, t: int) -> bool {
    bindings.dom().contains(b) && nodes.dom().contains(bindings[b])
        && nodes[bindings[b]].contains(t)
}

proof fn exact_interning(
    flat: Map<int, Set<int>>, bindings: Map<int, int>, nodes: Map<int, Set<int>>,
    b: int, t: int,
)
    requires
        flat.dom() == bindings.dom(),
        forall |k: int| #[trigger] bindings.dom().contains(k) ==>
            nodes.dom().contains(bindings[k]) && nodes[bindings[k]] == flat[k],
    ensures
        expand(bindings, nodes, b, t) == (flat.dom().contains(b) && flat[b].contains(t)),
{
    if flat.dom().contains(b) {
        assert(bindings.dom().contains(b));
    }
}

proof fn insert_vector(nodes: Map<int, Set<int>>, id: int, vector: Set<int>, other: int)
    requires !nodes.dom().contains(id) || nodes[id] == vector,
    ensures
        nodes.insert(id, vector)[id] == vector,
        nodes.dom().contains(other) ==> nodes.insert(id, vector)[other] == nodes[other],
{
}

// One induction step of the actual dictionary construction. Start with
// three empty maps. A fresh binding either reuses an equal vector or
// inserts one fresh node. All previously decoded tuples are preserved.
proof fn extend_graph(
    flat: Map<int, Set<int>>, bindings: Map<int, int>, nodes: Map<int, Set<int>>,
    key: int, id: int, vector: Set<int>,
)
    requires
        flat.dom() == bindings.dom(),
        !bindings.dom().contains(key),
        !nodes.dom().contains(id) || nodes[id] == vector,
        forall |k: int| #[trigger] bindings.dom().contains(k) ==>
            nodes.dom().contains(bindings[k]) && nodes[bindings[k]] == flat[k],
    ensures
        flat.insert(key, vector).dom() == bindings.insert(key, id).dom(),
        forall |k: int| #[trigger] bindings.insert(key, id).dom().contains(k) ==>
            nodes.insert(id, vector).dom().contains(bindings.insert(key, id)[k])
            && nodes.insert(id, vector)[bindings.insert(key, id)[k]] == flat.insert(key, vector)[k],
{
    assert(flat.insert(key, vector).dom() =~= bindings.insert(key, id).dom());
    assert forall |k: int| #[trigger] bindings.insert(key, id).dom().contains(k) implies
        nodes.insert(id, vector).dom().contains(bindings.insert(key, id)[k])
        && nodes.insert(id, vector)[bindings.insert(key, id)[k]] == flat.insert(key, vector)[k] by {
        if k != key {
            assert(bindings.dom().contains(k));
            insert_vector(nodes, id, vector, bindings[k]);
        }
    }
}

// Abstract scope identifiers are injective encodings of authenticated
// (tenant, revision, domain) tuples. Content identity is a host premise.
proof fn scoped_lookup(
    pages: Map<(int, int), Seq<u8>>, scope: int, foreign: int,
    address: int, bytes: Seq<u8>,
)
    requires scope != foreign,
    ensures
        pages.insert((foreign, address), bytes).dom().contains((scope, address))
            == pages.dom().contains((scope, address)),
        pages.dom().contains((scope, address)) ==>
            pages.insert((foreign, address), bytes)[(scope, address)] == pages[(scope, address)],
{
}

proof fn verified_append(payload: Seq<u8>, offset: int, end: int, prefix: Seq<u8>, page: Seq<u8>)
    requires
        0 <= offset < end <= payload.len(),
        prefix == payload.subrange(0, offset),
        page == payload.subrange(offset, end),
    ensures
        prefix + page == payload.subrange(0, end),
        end == payload.len() ==> prefix + page == payload,
{
    assert(prefix + page =~= payload.subrange(0, end));
    if end == payload.len() {
        assert(payload.subrange(0, end) =~= payload);
    }
}

// The executable classification enum has exactly ranks 0 through 3.
// Set membership represents a point of the fixed vocabulary.
spec fn family(f: ISet<Label>) -> bool {
    forall |x: Label| #[trigger] f.contains(x) ==> x.level <= 3
}

spec fn reaches(f: ISet<Label>, n: u8) -> bool {
    exists |x: Label| #[trigger] f.contains(x) && x.level >= n
}

spec fn below(f: ISet<Label>, n: u8) -> bool {
    exists |x: Label| #[trigger] f.contains(x) && x.level <= n
}

spec fn supremum(f: ISet<Label>) -> Label {
    Label {
        level: if reaches(f, 3) { 3 } else if reaches(f, 2) { 2 }
            else if reaches(f, 1) { 1 } else { 0 },
        compartments: ISet::new(|i: int|
            exists |x: Label| #[trigger] f.contains(x) && x.compartments.contains(i)),
        destinations: ISet::new(|i: int|
            forall |x: Label| #[trigger] f.contains(x) ==> x.destinations.contains(i)),
        purposes: ISet::new(|i: int|
            forall |x: Label| #[trigger] f.contains(x) ==> x.purposes.contains(i)),
    }
}

spec fn infimum(f: ISet<Label>) -> Label {
    Label {
        level: if below(f, 0) { 0 } else if below(f, 1) { 1 }
            else if below(f, 2) { 2 } else { 3 },
        compartments: ISet::new(|i: int|
            forall |x: Label| #[trigger] f.contains(x) ==> x.compartments.contains(i)),
        destinations: ISet::new(|i: int|
            exists |x: Label| #[trigger] f.contains(x) && x.destinations.contains(i)),
        purposes: ISet::new(|i: int|
            exists |x: Label| #[trigger] f.contains(x) && x.purposes.contains(i)),
    }
}

proof fn family_bounds(f: ISet<Label>, member: Label)
    requires family(f), f.contains(member),
    ensures
        flows(member, supremum(f)),
        flows(infimum(f), member),
        supremum(f).level <= 3, infimum(f).level <= 3,
{
    assert(member.level <= 3);
    assert(member.level >= 1 ==> reaches(f, 1));
    assert(member.level >= 2 ==> reaches(f, 2));
    assert(member.level >= 3 ==> reaches(f, 3));
    assert(member.level <= 0 ==> below(f, 0));
    assert(member.level <= 1 ==> below(f, 1));
    assert(member.level <= 2 ==> below(f, 2));
}

proof fn least_upper(f: ISet<Label>, upper: Label)
    requires family(f), upper.level <= 3,
        forall |x: Label| #[trigger] f.contains(x) ==> flows(x, upper),
    ensures flows(supremum(f), upper),
{
    assert forall |x: Label| #[trigger] f.contains(x) implies x.level <= upper.level by {
        assert(flows(x,upper));
    }
    assert forall |i: int| #[trigger] supremum(f).compartments.contains(i)
        implies upper.compartments.contains(i) by {
        let x = choose |x: Label| #[trigger] f.contains(x) && x.compartments.contains(i);
        assert(flows(x,upper));
    }
    assert forall |i: int| #[trigger] upper.destinations.contains(i)
        implies supremum(f).destinations.contains(i) by {
        assert forall |x: Label| #[trigger] f.contains(x) implies x.destinations.contains(i) by {
            assert(flows(x, upper));
        }
    }
    assert forall |i: int| #[trigger] upper.purposes.contains(i)
        implies supremum(f).purposes.contains(i) by {
        assert forall |x: Label| #[trigger] f.contains(x) implies x.purposes.contains(i) by {
            assert(flows(x, upper));
        }
    }
}

proof fn greatest_lower(f: ISet<Label>, lower: Label)
    requires family(f), lower.level <= 3,
        forall |x: Label| #[trigger] f.contains(x) ==> flows(lower, x),
    ensures flows(lower, infimum(f)),
{
    assert forall |x: Label| #[trigger] f.contains(x) implies lower.level <= x.level by {
        assert(flows(lower,x));
    }
    assert forall |i: int| #[trigger] lower.compartments.contains(i)
        implies infimum(f).compartments.contains(i) by {
        assert forall |x: Label| #[trigger] f.contains(x) implies x.compartments.contains(i) by {
            assert(flows(lower,x));
        }
    }
    assert forall |i: int| #[trigger] infimum(f).destinations.contains(i)
        implies lower.destinations.contains(i) by {
        let x = choose |x: Label| #[trigger] f.contains(x) && x.destinations.contains(i);
        assert(flows(lower,x));
    }
    assert forall |i: int| #[trigger] infimum(f).purposes.contains(i)
        implies lower.purposes.contains(i) by {
        let x = choose |x: Label| #[trigger] f.contains(x) && x.purposes.contains(i);
        assert(flows(lower,x));
    }
}

proof fn empty_family(candidate: Label)
    requires candidate.level <= 3,
    ensures flows(supremum(ISet::empty()), candidate),
        flows(candidate, infimum(ISet::empty())),
        supremum(ISet::empty()).level == 0,
        infimum(ISet::empty()).level == 3,
{
    least_upper(ISet::empty(), candidate);
    greatest_lower(ISet::empty(), candidate);
}

// Choosing another witness may add checks. It cannot remove obligations
// or downgrade any previously observed value or branch predicate.
proof fn no_alternative_release(
    previous: Label, branch: Label, sink: Label,
    actual: Set<int>, alternative: Set<int>, live: Set<int>,
)
    ensures
        (flows(join(previous,branch), sink) && actual.union(alternative).subset_of(live)) ==
        (flows(previous, sink) && flows(branch, sink) && actual.subset_of(live)
            && alternative.subset_of(live)),
        !flows(branch, sink) ==> !flows(join(previous, branch), sink),
        !actual.subset_of(live) ==> !actual.union(alternative).subset_of(live),
{
    product_bounds(previous, branch, sink);
    compose(actual, alternative, live, 0);
}

} // verus!
