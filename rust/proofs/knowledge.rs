//! Finite certificate replay, overdeletion and integer port compatibility.

use vstd::prelude::*;
use vstd::iset::ISet;

#[path = "../src/knowledge_kernel.rs"]
mod kernel;

fn main() {}

#[verus_verify]
fn survivor_step(depth: usize, head: usize, alive: bool) {
    let witness = kernel::retained_premise(alive, depth, Some(head));
    let alternative = kernel::retained_premise(alive, depth, None);
    proof! {
        assert(witness ==> alternative && depth < head);
        assert(alternative == alive);
        assert(alternative && depth < head ==> witness);
    }
}

/// Every populated role fits the maximum occurrence stream and its 54
/// pages plus one partial page for the header. Empty streams bypass this
/// decision and must have neither a header nor a manifest.
#[verus_verify]
fn segment_admission(role: u8, count: u32, bytes: u32) {
    let fits = kernel::segment_extent(role, count, bytes);
    proof! {
        assert(fits ==> 1 <= role <= 5 && 0 < count <= 65536);
        assert(fits && role != 5 ==> count <= 16384);
        assert(fits ==> 3 * count <= bytes <= 1769472);
        assert(fits ==> bytes + 44 <= 55 * 32768);
        assert(fits && role == 1 ==> bytes == count * 39);
    }
}

/// Legacy admission is partitioned by exact kind. Neither a refreshed
/// pin nor a warm decode can supply a missing P2 capability. This scalar
/// check relies on the reader supplying the host's actual requirement.
#[verus_verify]
fn profile_admission(version: u32, kind: u32) {
    use kernel::MinimumProfile;
    let legacy = kernel::legacy_profile(version, kind, MinimumProfile::Legacy);
    let ordinary = kernel::legacy_profile(version, kind, MinimumProfile::Definitions);
    let revision = kernel::legacy_profile(version, kind, MinimumProfile::Revision);
    let snapshot = kernel::legacy_profile(version, kind, MinimumProfile::Snapshot);
    let knowledge = kernel::legacy_profile(version, kind, MinimumProfile::Knowledge);
    let p2 = kernel::legacy_profile(version, kind, MinimumProfile::P2);
    proof! {
        assert(!p2);
        assert(legacy == (ordinary || revision || snapshot || knowledge));
        assert(ordinary ==> !revision && !snapshot && !knowledge);
        assert(revision ==> !snapshot && !knowledge);
        assert(snapshot ==> !knowledge);
        assert(legacy ==> (version == 1 || version == 2) && kind <= 3);
    }
}

/// The runtime supplies endpoint comparisons from the checked forest.
#[verus_verify]
fn equality_coverage(same:bool) {
    let required = kernel::equality_edge(true,same);
    let negative = kernel::equality_edge(false,same);
    proof! {
        assert(required == same);
        assert(negative);
    }
}

/// Survivors have arrival zero. A new positive round may use them on
/// either side of the pivot, never as its arrival. Encoding and index
/// completeness are caller obligations.
#[verus_verify]
fn survivor_pivot(position: usize, pivot: usize, arrival: usize, round: usize) {
    let survivor = kernel::delta_member(position, pivot, 0, round);
    let fresh = kernel::delta_member(pivot, pivot, arrival, round);
    proof! {
        assert(round > 0 ==> (survivor == (position != pivot)));
        assert(round > 0 && fresh ==> arrival > 0 && arrival == round);
    }
}

#[verus_verify]
fn interval_substitution(lo: i64, hi: i64, a: i64, b: i64, value: i64) {
    let fits = kernel::covers(lo, hi, a, b);
    proof! {
        assert(fits && a <= value && value <= b ==> lo <= value && value <= hi);
        assert(a <= b && !fits ==> a < lo || b > hi);
    }
}

#[verus_verify]
fn step_or_missing(body: bool, known: bool) {
    let step = kernel::follows(body, known);
    proof! {
        assert(!step == (body ==> known));
        assert(step ==> body && !known);
    }
}

#[verus_verify]
fn interval_partition(start: i64, middle: i64, end: i64, t: i64) {
    let a = kernel::within(start, middle, t);
    let b = kernel::within(middle, end, t);
    let whole = kernel::within(start, end, t);
    proof! {
        assert(!(a && b));
        assert(start <= middle && middle <= end ==> (whole == (a || b)));
        assert(start >= end ==> !whole);
    }
}

#[verus_verify]
fn dimensional_admission(kind: bool, dimensions: bool, a: i8, b: i8) {
    let accept = kernel::compatible(kind, dimensions);
    let combined = kernel::exponent(a, b, false);
    proof! { assert(accept == (kind && dimensions)); }
    if let Some(axis) = combined {
        let restored = kernel::exponent(axis, b, true);
        proof! { assert(restored == Some(a)); }
    }
}

#[verus_verify]
fn coordinate_arithmetic(a: i64, b: u32, c: i64, d: u32) {
    let product = kernel::product(a, c);
    let plus = kernel::shift(a, b, c, d, false);
    let minus = kernel::shift(a, b, c, d, true);
    proof! {
        assert(product == a * c);
        assert(plus + minus == 2 * (a * d));
        assert(plus - minus == 2 * (b * c));
    }
}

#[verus_verify]
fn topological_step(source: usize, target: usize) {
    let accepts = kernel::precedes(source, target);
    let reverse = kernel::precedes(target, source);
    proof! {
        assert(accepts ==> source < target && !reverse);
        assert(source == target ==> !accepts && !reverse);
    }
}

#[verus_verify]
fn grounding_digit(count: usize, width: usize, limit: usize, rank: usize) {
    let size = kernel::bounded_product(count, width, limit);
    let pair = kernel::coordinate(rank, width);
    if let Some(n) = size {
        if rank < n {
            proof! {
                assert(n == count * width);
                assert(width > 0) by (nonlinear_arith)
                    requires n == count * width, rank < n;
                assert(pair.is_some());
            }
            if let Some((outer, inner)) = pair {
                proof! {
                    vstd::arithmetic::div_mod::lemma_fundamental_div_mod(rank as int, width as int);
                    assert(inner < width);
                    assert(rank == outer * width + inner) by (nonlinear_arith)
                        requires rank == width * outer + inner;
                    assert(outer < count) by (nonlinear_arith)
                        requires rank == outer * width + inner, width > 0,
                            rank < count * width, inner >= 0;
                }
            }
        }
    }
}

#[verus_verify]
fn refinement_chain(lo:i64, hi:i64, a:i64, b:i64, x:i64, y:i64, value:i64) {
    let outer = kernel::covers(lo,hi,a,b);
    let inner = kernel::covers(a,b,x,y);
    let direct = kernel::covers(lo,hi,x,y);
    let admitted = kernel::covers(x,y,value,value);
    proof! {
        assert(outer && inner ==> direct);
        assert(outer && inner && admitted ==> lo <= value && value <= hi);
    }
}

#[verus_verify]
fn pivot_admission(position: usize, pivot: usize, depth: usize, round: usize) {
    let fits = kernel::delta_member(position, pivot, depth, round);
    proof! {
        assert(fits == (depth <= round && (position < pivot ==> depth < round)
            && (position == pivot ==> depth == round)));
    }
}

verus! {

/// Abstract point-tick model with signed 64-bit ticks and unsigned 64-bit
/// offsets. Widen before arithmetic. Endpoint admission is necessary even
/// when a particular interior shift fits. Inverse intervals are inclusive.
proof fn shift_bounds(t: int, e: int, l: int, u: int, d: int)
    requires
        i64::MIN <= t <= i64::MAX,
        i64::MIN <= e <= i64::MAX,
        0 <= l <= d <= u <= u64::MAX,
    ensures
        i128::MIN <= t - u <= t - d <= t - l <= i128::MAX,
        i128::MIN <= t + l <= t + d <= t + u <= i128::MAX,
        i128::MIN <= e - u <= e - l <= i128::MAX,
        i128::MIN <= e + l <= e + u <= i128::MAX,
        i64::MIN <= t - u && t - l <= i64::MAX ==> i64::MIN <= t - d <= i64::MAX,
        i64::MIN <= t + l && t + u <= i64::MAX ==> i64::MIN <= t + d <= i64::MAX,
        (t - u <= e <= t - l) == (e + l <= t <= e + u),
        (t + l <= e <= t + u) == (e - u <= t <= e - l),
        (e == t - d) == (t == e + d),
        (e == t + d) == (t == e - d),
{
}

spec fn clipped_rank(first: int, last: int, point: int) -> int {
    if point < first { 1 }
    else if point > last { last - first + 2 }
    else { 1 + point - first }
}

/// Map a finite window to positive History ranks. A mathematical endpoint
/// after the last tick uses the extra rank even when last is i64::MAX.
/// The caller establishes the point encoding and checks the window bound.
proof fn window_rank(first: int, last: int, t: int, a: int, b: int)
    requires
        i64::MIN <= first <= t <= last <= i64::MAX,
        last - first + 1 <= 4096,
    ensures
        1 <= 1 + t - first <= 4096,
        1 <= clipped_rank(first, last, a) <= last - first + 2 <= 4097,
        1 <= clipped_rank(first, last, b) <= last - first + 2,
        (a <= t < b) == (clipped_rank(first, last, a) <= 1 + t - first
            < clipped_rank(first, last, b)),
{
}

spec fn owns_round(depths: Seq<nat>, round: nat, pivot: int) -> bool {
    0 <= pivot < depths.len() && depths[pivot] == round &&
        forall |i:int| 0 <= i < depths.len() ==> #[trigger] depths[i] <= round
            && (i < pivot ==> depths[i] < round)
}

/// A realized substitution is enumerated by at most one round and pivot.
proof fn unique_pivot(d: Seq<nat>, a: nat, b: nat, p: int, q: int)
    requires owns_round(d,a,p), owns_round(d,b,q)
    ensures a == b, p == q
{
    assert(d[p] <= b);
    assert(d[q] <= a);
    if p < q { assert(d[p] < b); }
    if q < p { assert(d[q] < a); }
}

/// Every nonempty ground body has a latest premise and a leftmost tie.
proof fn complete_pivot(d: Seq<nat>) -> (pivot: int)
    requires d.len() > 0
    ensures 0 <= pivot < d.len(), owns_round(d, d[pivot], pivot)
    decreases d.len()
{
    let last = d.len() - 1;
    if last == 0 {
        assert forall |i:int| 0 <= i < d.len() implies #[trigger] d[i] <= d[0]
            && (i < 0 ==> d[i] < d[0]) by { assert(i == 0); }
        return 0;
    }
    let prev = d.drop_last();
    let p = complete_pivot(prev);
    assert(prev[p] == d[p]);
    let owner = if d[p] >= d[last] { p } else { last };
    assert forall |i:int| 0 <= i < d.len() implies #[trigger] d[i] <= d[owner]
        && (i < owner ==> d[i] < d[owner]) by {
        if i < last {
            assert(prev[i] == d[i]);
            assert(prev[i] <= prev[p]);
        } else {
            assert(i == last);
        }
    }
    owner
}

// The relation is arbitrary. It may include edges inferred from writes,
// triggers or pipeline declarations. A path has at least one node.
spec fn ordered(edge: spec_fn(int,int) -> bool, rank: spec_fn(int) -> int) -> bool {
    forall |a: int, b: int| #[trigger] edge(a,b) ==> rank(a) < rank(b)
}

spec fn walk(edge: spec_fn(int,int) -> bool, path: Seq<int>) -> bool
    decreases path.len()
{
    path.len() > 0 && (path.len() == 1 || (
        walk(edge,path.drop_last()) && edge(path.drop_last().last(), path.last())
    ))
}

proof fn no_operational_cycle(
    edge: spec_fn(int,int) -> bool, rank: spec_fn(int) -> int, path: Seq<int>,
)
    requires ordered(edge,rank), walk(edge,path), path.len() > 1,
    ensures rank(path[0]) + path.len() - 1 <= rank(path.last()), path[0] != path.last(),
    decreases path.len()
{
    let prefix = path.drop_last();
    assert(prefix[0] == path[0]);
    assert(edge(prefix.last(),path.last()));
    assert(rank(prefix.last()) < rank(path.last()));
    if prefix.len() > 1 {
        no_operational_cycle(edge,rank,prefix);
    } else {
        assert(prefix.last() == prefix[0]);
    }
}


struct Rule {
    id: u16,
    body: ISet<int>,
    head: int,
}

spec fn model(facts: ISet<int>, rules: ISet<Rule>, m: ISet<int>) -> bool {
    facts.subset_of(m) && forall |r: Rule| #[trigger] rules.contains(r)
        ==> (r.body.subset_of(m) ==> m.contains(r.head))
}

spec fn replay(facts: ISet<int>, trace: Seq<Rule>) -> ISet<int>
    decreases trace.len()
{
    if trace.len() == 0 { facts }
    else { replay(facts, trace.drop_last()).insert(trace.last().head) }
}

spec fn valid(facts: ISet<int>, rules: ISet<Rule>, trace: Seq<Rule>) -> bool
    decreases trace.len()
{
    if trace.len() == 0 { true }
    else {
        let r = trace.last();
        let before = replay(facts, trace.drop_last());
        valid(facts, rules, trace.drop_last()) && rules.contains(r)
            && r.body.subset_of(before) && !before.contains(r.head)
    }
}

proof fn sound_prefix(facts: ISet<int>, rules: ISet<Rule>, trace: Seq<Rule>, m: ISet<int>)
    requires valid(facts, rules, trace), model(facts, rules, m),
    ensures facts.subset_of(replay(facts,trace)), replay(facts,trace).subset_of(m),
    decreases trace.len()
{
    if trace.len() > 0 {
        let r = trace.last();
        let before = replay(facts, trace.drop_last());
        sound_prefix(facts,rules,trace.drop_last(),m);
        assert(r.body.subset_of(before));
        assert(r.body.subset_of(m));
        assert(rules.contains(r));
        assert(m.contains(r.head));
    }
}

spec fn certified(facts: ISet<int>, rules: ISet<Rule>, trace: Seq<Rule>) -> bool {
    valid(facts,rules,trace) && model(facts,rules,replay(facts,trace))
}

// Completeness for positive ground entailment by instantiating the
// universal quantifier with the saturated replay itself.
proof fn exact_entailment(facts: ISet<int>, rules: ISet<Rule>, trace: Seq<Rule>, atom: int)
    requires certified(facts,rules,trace),
    ensures replay(facts,trace).contains(atom) ==
        (forall |m: ISet<int>| #[trigger] model(facts,rules,m) ==> m.contains(atom)),
{
    if replay(facts,trace).contains(atom) {
        assert forall |m: ISet<int>| #[trigger] model(facts,rules,m) implies m.contains(atom) by {
            sound_prefix(facts,rules,trace,m);
        }
    } else {
        assert(model(facts,rules,replay(facts,trace)));
    }
}

// The cone includes every removed seed and is forward closed under
// every rule edge. Joining it to any new model gives an old model.
proof fn surviving_facts(
    old_facts: ISet<int>, new_facts: ISet<int>, rules: ISet<Rule>,
    prior: Seq<Rule>, cone: ISet<int>, m: ISet<int>,
)
    requires
        certified(old_facts,rules,prior), model(new_facts,rules,m),
        old_facts.subset_of(new_facts.union(cone)),
        forall |r: Rule| #[trigger] rules.contains(r) && !cone.contains(r.head)
            ==> r.body.disjoint(cone),
    ensures replay(old_facts,prior).difference(cone).subset_of(m),
{
    let extended = m.union(cone);
    assert(old_facts.subset_of(extended));
    assert forall |r: Rule| #[trigger] rules.contains(r) && r.body.subset_of(extended)
        implies extended.contains(r.head) by {
        if !cone.contains(r.head) && r.body.subset_of(extended) {
            assert(r.body.disjoint(cone));
            assert(r.body.subset_of(m));
            assert(m.contains(r.head));
        }
    }
    assert(model(old_facts,rules,extended));
    sound_prefix(old_facts,rules,prior,extended);
}

// Applies to every edit where both the incremental trace and the fresh
// trace pass independent replay against exactly the same new snapshot.
proof fn edit_equivalence(facts: ISet<int>, rules: ISet<Rule>, delta: Seq<Rule>, fresh: Seq<Rule>)
    requires certified(facts,rules,delta), certified(facts,rules,fresh),
    ensures replay(facts,delta) =~= replay(facts,fresh),
{
    sound_prefix(facts,rules,delta,replay(facts,fresh));
    sound_prefix(facts,rules,fresh,replay(facts,delta));
}

// A head budget is finite and has one element per distinct head
// (one head can have many source clauses). Only a new head consumes fuel.
spec fn covers_missing(rules: ISet<Rule>, known: ISet<int>, fuel: Set<int>) -> bool {
    forall |r: Rule| #[trigger] rules.contains(r) && !known.contains(r.head)
        ==> fuel.contains(r.head)
}

proof fn facts_present(facts: ISet<int>, trace: Seq<Rule>)
    ensures facts.subset_of(replay(facts,trace)),
    decreases trace.len()
{
    if trace.len() > 0 {
        facts_present(facts,trace.drop_last());
    }
}

proof fn extend(
    facts: ISet<int>, rules: ISet<Rule>, trace: Seq<Rule>, rule: Rule,
)
    requires valid(facts,rules,trace), rules.contains(rule),
        rule.body.subset_of(replay(facts,trace)),
        !replay(facts,trace).contains(rule.head),
    ensures valid(facts,rules,trace.push(rule)),
        replay(facts,trace.push(rule)) == replay(facts,trace).insert(rule.head),
{
    assert(trace.push(rule).drop_last() =~= trace);
    assert(trace.push(rule).last() == rule);
}

// Construct a saturated witness from any grounded prefix, including the
// empty prefix. Disabled or redundant clauses cannot spend fuel.
proof fn complete(
    facts: ISet<int>, rules: ISet<Rule>, trace: Seq<Rule>, fuel: Set<int>,
) -> (out: Seq<Rule>)
    requires valid(facts,rules,trace), covers_missing(rules,replay(facts,trace),fuel),
    ensures certified(facts,rules,out), out.len() <= trace.len() + fuel.len(),
        forall |i:int| 0 <= i < trace.len() ==> #[trigger] out[i] == trace[i], trace.len() <= out.len(),
    decreases fuel.len()
{
    let known = replay(facts,trace);
    facts_present(facts,trace);
    if model(facts,rules,known) {
        trace
    } else {
        assert(exists |r: Rule| #[trigger] rules.contains(r)
            && r.body.subset_of(known) && !known.contains(r.head));
        let r = choose |r: Rule| #[trigger] rules.contains(r)
            && r.body.subset_of(known) && !known.contains(r.head);
        extend(facts,rules,trace,r);
        assert(fuel.contains(r.head));
        let rest = fuel.remove(r.head);
        assert(rest.len() + 1 == fuel.len());
        assert forall |other: Rule| #[trigger] rules.contains(other)
            && !known.insert(r.head).contains(other.head)
            implies rest.contains(other.head) by {
            assert(fuel.contains(other.head));
        }
        let result = complete(facts,rules,trace.push(r),rest);
        assert forall |i:int| 0 <= i < trace.len() implies #[trigger] result[i] == trace[i] by {
            assert(result[i] == trace.push(r)[i]);
        }
        result
    }
}

spec fn closed_cone(rules: ISet<Rule>, cone: ISet<int>) -> bool {
    forall |r: Rule| #[trigger] rules.contains(r) && !cone.contains(r.head)
        ==> r.body.disjoint(cone)
}

// Overdelete even through disabled clauses, because an alternative support
// may disappear or appear in the same edit. Prove minimality among forward
// closed supersets, not minimality among sets of actually lost conclusions.
proof fn invalidate(
    rules: ISet<Rule>, seed: ISet<int>, fuel: Set<int>,
) -> (cone: ISet<int>)
    requires covers_missing(rules,seed,fuel),
    ensures closed_cone(rules,cone), seed.subset_of(cone),
        forall |other: ISet<int>| #[trigger] closed_cone(rules,other)
            && seed.subset_of(other) ==> cone.subset_of(other),
    decreases fuel.len()
{
    if closed_cone(rules,seed) {
        seed
    } else {
        assert(exists |r: Rule| #[trigger] rules.contains(r)
            && !seed.contains(r.head) && !r.body.disjoint(seed));
        let r = choose |r: Rule| #[trigger] rules.contains(r)
            && !seed.contains(r.head) && !r.body.disjoint(seed);
        assert(fuel.contains(r.head));
        let rest = fuel.remove(r.head);
        let next = seed.insert(r.head);
        assert forall |other: Rule| #[trigger] rules.contains(other)
            && !next.contains(other.head) implies rest.contains(other.head) by {
            assert(fuel.contains(other.head));
        }
        let result = invalidate(rules,next,rest);
        assert forall |other: ISet<int>| #[trigger] closed_cone(rules,other)
            && seed.subset_of(other) implies result.subset_of(other) by {
            if !other.contains(r.head) {
                assert(r.body.disjoint(other));
                assert(r.body.disjoint(seed));
            }
            assert(next.subset_of(other));
        }
        result
    }
}

// Reuse exactly the old first witnesses whose head was neither invalidated
// nor promoted to a new fact. The prefix stays replayable over the new base.
proof fn retain(
    rules: ISet<Rule>, old: ISet<int>, new: ISet<int>,
    prior: Seq<Rule>, cone: ISet<int>,
) -> (out: Seq<Rule>)
    requires valid(old,rules,prior), old.difference(new).subset_of(cone),
        closed_cone(rules,cone),
    ensures valid(new,rules,out), out.len() <= prior.len(),
        replay(new,out) =~= new.union(replay(old,prior).difference(cone)),
    decreases prior.len()
{
    if prior.len() == 0 {
        assert(new.union(old.difference(cone)) =~= new);
        Seq::empty()
    } else {
        let p = prior.drop_last();
        let k = retain(rules,old,new,p,cone);
        let r = prior.last();
        let before = replay(old,p);
        let known = replay(new,k);
        assert(before.insert(r.head) == replay(old,prior));
        if cone.contains(r.head) || known.contains(r.head) {
            assert(known =~= new.union(replay(old,prior).difference(cone)));
            k
        } else {
            assert(rules.contains(r));
            assert(r.body.disjoint(cone));
            assert(r.body.subset_of(before));
            assert(r.body.subset_of(known));
            extend(new,rules,k,r);
            assert(known.insert(r.head) =~= new.union(replay(old,prior).difference(cone)));
            k.push(r)
        }
    }
}

// The initial dirty-set cover in Work::resume includes every enabled rule
// with an absent head. It is enough to seed producers of invalidated heads
// and direct consumers of newly inserted facts.
proof fn dirty_cover(
    old: ISet<int>, new: ISet<int>, rules: ISet<Rule>,
    prior: Seq<Rule>, cone: ISet<int>, kept: Seq<Rule>, r: Rule,
)
    requires certified(old,rules,prior), rules.contains(r),
        replay(new,kept) =~= new.union(replay(old,prior).difference(cone)),
        !replay(new,kept).contains(r.head), r.body.subset_of(replay(new,kept)),
    ensures cone.contains(r.head) || !r.body.disjoint(new.difference(old)),
{
    if r.body.disjoint(new.difference(old)) {
        facts_present(old,prior);
        assert(r.body.subset_of(replay(old,prior)));
        assert(replay(old,prior).contains(r.head));
    }
}

// Every enabled rule with a missing head must be pending. Redundant
// obligations can remain on the queue until popped.
spec fn ready(
    rules: ISet<Rule>, known: ISet<int>, pending: Set<Rule>,
) -> bool {
    (forall |r: Rule| #[trigger] pending.contains(r) ==> rules.contains(r)) &&
    (forall |r: Rule| #[trigger] rules.contains(r) && r.body.subset_of(known)
        && !known.contains(r.head) ==> pending.contains(r))
}

spec fn indexed(rules: ISet<Rule>, index: spec_fn(int) -> Set<Rule>) -> bool {
    forall |a: int, r: Rule| #[trigger] index(a).contains(r) ==
        (rules.contains(r) && r.body.contains(a))
}

// A scheduler can implement smallest-key-first or another selection
// policy. Fairness is unnecessary because every pop spends finite fuel.
spec fn selects(pick: spec_fn(Set<Rule>) -> Rule) -> bool {
    forall |queue: Set<Rule>| (exists |r:Rule| #[trigger] queue.contains(r))
        ==> queue.contains(#[trigger] pick(queue))
}

spec fn any_pending(queue: Set<Rule>) -> Rule {
    choose |r:Rule| #[trigger] queue.contains(r)
}

// Lexicographic progress under any choice among pending keys. A successful
// pop consumes a distinct head. Otherwise the pending set strictly shrinks.
proof fn finish(
    facts: ISet<int>, rules: ISet<Rule>, trace: Seq<Rule>, fuel: Set<int>,
    pending: Set<Rule>, index: spec_fn(int) -> Set<Rule>,
    pick: spec_fn(Set<Rule>) -> Rule,
) -> (out: Seq<Rule>)
    requires selects(pick), valid(facts,rules,trace), covers_missing(rules,replay(facts,trace),fuel),
        indexed(rules,index), ready(rules,replay(facts,trace),pending),
    ensures certified(facts,rules,out), out.len() <= trace.len() + fuel.len(),
    decreases fuel.len(), pending.len()
{
    let known = replay(facts,trace);
    facts_present(facts,trace);
    if exists |r: Rule| #[trigger] pending.contains(r) {
        let r = pick(pending);
        assert(pending.contains(r));
        let rest = pending.remove(r);
        assert(rules.contains(r));
        if r.body.subset_of(known) && !known.contains(r.head) {
            extend(facts,rules,trace,r);
            let next = known.insert(r.head);
            let dirty = rest.union(index(r.head));
            assert forall |other: Rule| #[trigger] dirty.contains(other)
                implies rules.contains(other) by {
                if !rest.contains(other) { assert(index(r.head).contains(other)); }
            }
            assert forall |other: Rule| #[trigger] rules.contains(other)
                && other.body.subset_of(next) && !next.contains(other.head)
                implies dirty.contains(other) by {
                if other.body.contains(r.head) {
                    assert(index(r.head).contains(other));
                } else {
                    assert(other.body.subset_of(known));
                    assert(pending.contains(other));
                    assert(other != r);
                }
            }
            assert(fuel.contains(r.head));
            let left = fuel.remove(r.head);
            assert forall |other: Rule| #[trigger] rules.contains(other)
                && !next.contains(other.head) implies left.contains(other.head) by {
                assert(fuel.contains(other.head));
            }
            finish(facts,rules,trace.push(r),left,dirty,index,pick)
        } else {
            assert forall |other: Rule| #[trigger] rules.contains(other)
                && other.body.subset_of(known) && !known.contains(other.head)
                implies rest.contains(other) by {
                assert(pending.contains(other));
                assert(other != r);
            }
            assert(ready(rules,known,rest));
            finish(facts,rules,trace,fuel,rest,index,pick)
        }
    } else {
        assert(model(facts,rules,known));
        trace
    }
}

proof fn head_budget(domain: Set<Rule>) -> (heads: Set<int>)
    ensures heads.len() <= domain.len(),
        forall |r: Rule| #[trigger] domain.contains(r) ==> heads.contains(r.head),
    decreases domain.len()
{
    if exists |r: Rule| #[trigger] domain.contains(r) {
        let r = choose |r: Rule| #[trigger] domain.contains(r);
        let rest = domain.remove(r);
        let before = head_budget(rest);
        let result = before.insert(r.head);
        assert forall |other: Rule| #[trigger] domain.contains(other)
            implies result.contains(other.head) by {
            if other != r {
                assert(rest.contains(other));
                assert(before.contains(other.head));
            }
        }
        result
    } else {
        Set::empty()
    }
}

// Bound every valid trace, including retained prefixes with newly appended
// witnesses, by the number of distinct possible heads in its program.
proof fn step_bound(
    facts: ISet<int>, rules: ISet<Rule>, trace: Seq<Rule>, budget: Set<int>,
)
    requires valid(facts,rules,trace),
        forall |r: Rule| #[trigger] rules.contains(r)
            && replay(facts,trace).contains(r.head) ==> budget.contains(r.head),
    ensures trace.len() <= budget.len(),
    decreases trace.len()
{
    if trace.len() > 0 {
        let r = trace.last();
        let p = trace.drop_last();
        let before = replay(facts,p);
        let known = replay(facts,trace);
        assert(rules.contains(r));
        assert(!before.contains(r.head));
        assert(known.contains(r.head));
        assert(budget.contains(r.head));
        let remaining = budget.remove(r.head);
        assert forall |other: Rule| #[trigger] rules.contains(other)
            && before.contains(other.head) implies remaining.contains(other.head) by {
            assert(known.contains(other.head));
            assert(budget.contains(other.head));
            assert(other.head != r.head);
        }
        step_bound(facts,rules,p,remaining);
    }
}

proof fn revised_under(
    old: ISet<int>, new: ISet<int>, rules: ISet<Rule>,
    prior: Seq<Rule>, domain: Set<Rule>, pick: spec_fn(Set<Rule>) -> Rule,
) -> (answer: (Seq<Rule>, Seq<Rule>))
    requires selects(pick), certified(old,rules,prior),
        forall |r: Rule| #[trigger] rules.contains(r) == domain.contains(r),
    ensures certified(new,rules,answer.0), certified(new,rules,answer.1),
        answer.0.len() <= domain.len(), answer.1.len() <= domain.len(),
        replay(new,answer.0) =~= replay(new,answer.1),
{
    let heads = head_budget(domain);
    assert forall |r: Rule| #[trigger] rules.contains(r)
        implies heads.contains(r.head) by { assert(domain.contains(r)); }
    let cone = invalidate(rules,old.difference(new),heads);
    let kept = retain(rules,old,new,prior,cone);
    let known = replay(new,kept);
    let pending = domain.filter(|r: Rule|
        cone.contains(r.head) || !r.body.disjoint(new.difference(old)));
    assert forall |r: Rule| #[trigger] pending.contains(r) implies rules.contains(r)
        by { assert(domain.contains(r)); }
    assert forall |r: Rule| #[trigger] rules.contains(r) && r.body.subset_of(known)
        && !known.contains(r.head) implies pending.contains(r) by {
        dirty_cover(old,new,rules,prior,cone,kept,r);
        assert(domain.contains(r));
    }
    let index = |a: int| domain.filter(|r: Rule| r.body.contains(a));
    assert forall |a: int, r: Rule| #[trigger] index(a).contains(r)
        == (rules.contains(r) && r.body.contains(a)) by {
        assert(domain.contains(r) == rules.contains(r));
    }
    let delta = finish(new,rules,kept,heads,pending,index,pick);
    step_bound(new,rules,delta,heads);
    let fresh = complete(new,rules,Seq::empty(),heads);
    edit_equivalence(new,rules,delta,fresh);
    (delta,fresh)
}

// Both runs are constructed here. The caller supplies only the exact old
// certificate and a finite rule domain shared by the two revisions.
proof fn revised_closure(
    old: ISet<int>, new: ISet<int>, rules: ISet<Rule>,
    prior: Seq<Rule>, domain: Set<Rule>,
) -> (answer: (Seq<Rule>, Seq<Rule>))
    requires certified(old,rules,prior),
        forall |r: Rule| #[trigger] rules.contains(r) == domain.contains(r),
    ensures certified(new,rules,answer.0), certified(new,rules,answer.1),
        answer.0.len() <= domain.len(), answer.1.len() <= domain.len(),
        replay(new,answer.0) =~= replay(new,answer.1),
{
    let pick = |queue:Set<Rule>| any_pending(queue);
    assert forall |queue:Set<Rule>| (exists |r:Rule| #[trigger] queue.contains(r))
        implies queue.contains(#[trigger] pick(queue)) by {
        assert(queue.contains(any_pending(queue)));
    }
    revised_under(old,new,rules,prior,domain,pick)
}

// The last axis varies fastest. Repeated occurrences of a variable use
// the same digit. There is one tuple, the empty tuple, over zero axes.
spec fn cardinal(width: Seq<int>) -> int
    decreases width.len()
{
    if width.len() == 0 { 1 }
    else { cardinal(width.drop_last()) * width.last() }
}

spec fn positive(width: Seq<int>) -> bool
    decreases width.len()
{
    width.len() == 0 || (width.last() > 0 && positive(width.drop_last()))
}

spec fn fits(width: Seq<int>, tuple: Seq<int>) -> bool
    decreases width.len()
{
    width.len() == tuple.len() && (width.len() == 0 || (
        0 <= tuple.last() < width.last() && fits(width.drop_last(),tuple.drop_last())
    ))
}

spec fn number(width: Seq<int>, tuple: Seq<int>) -> int
    decreases width.len()
{
    if width.len() == 0 { 0 }
    else { number(width.drop_last(),tuple.drop_last()) * width.last() + tuple.last() }
}

spec fn decode(width: Seq<int>, n: int) -> Seq<int>
    decreases width.len()
{
    if width.len() == 0 { Seq::empty() }
    else { decode(width.drop_last(),n / width.last()).push(n % width.last()) }
}

proof fn enumerate(width: Seq<int>, n: int)
    requires positive(width), 0 <= n < cardinal(width),
    ensures fits(width,decode(width,n)), number(width,decode(width,n)) == n,
    decreases width.len()
{
    if width.len() > 0 {
        let w = width.last();
        let p = width.drop_last();
        let q = n/w;
        let r = n%w;
        let digits = decode(p,q);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(n,w);
        assert(0 <= r < w);
        assert(0 <= q < cardinal(p)) by (nonlinear_arith)
            requires 0 <= n < cardinal(p) * w, w > 0, n == w * q + r, 0 <= r < w;
        enumerate(p,q);
        assert(digits.push(r).drop_last() =~= digits);
        assert(digits.push(r).last() == r);
        assert(decode(width,n) == digits.push(r));
        assert(q * w + r == n) by (nonlinear_arith) requires n == w * q + r;
    }
}

proof fn represent(width: Seq<int>, tuple: Seq<int>)
    requires positive(width), fits(width,tuple),
    ensures 0 <= number(width,tuple) < cardinal(width),
        decode(width,number(width,tuple)) =~= tuple,
    decreases width.len()
{
    if width.len() > 0 {
        let p = width.drop_last();
        let t = tuple.drop_last();
        represent(p,t);
        let q = number(p,t);
        let r = tuple.last();
        let w = width.last();
        let n = number(width,tuple);
        assert(0 <= n < cardinal(p) * w) by (nonlinear_arith)
            requires 0 <= q < cardinal(p), 0 <= r < w, n == q * w + r;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(n,w,q,r);
        assert(t.push(r) =~= tuple);
    } else {
        assert(tuple =~= Seq::<int>::empty());
    }
}

// Names are abstract identities within a checked clause. A tuple position
// selects a constant rank in the nominal domain assigned to that variable.
spec fn unique(names: Seq<int>) -> bool {
    forall |i:int, j:int| 0 <= i < names.len() && 0 <= j < names.len()
        && #[trigger] names[i] == #[trigger] names[j] ==> i == j
}

spec fn slot(names: Seq<int>, key: int) -> int {
    choose |i:int| 0 <= i < names.len() && #[trigger] names[i] == key
}

proof fn resolve_name(names: Seq<int>, position: int)
    requires unique(names), 0 <= position < names.len(),
    ensures slot(names,names[position]) == position,
{
    let key = names[position];
    assert(exists |i:int| 0 <= i < names.len() && #[trigger] names[i] == key);
    let p = slot(names,key);
    assert(0 <= p < names.len() && names[p] == key);
}

proof fn digit_range(width: Seq<int>, tuple: Seq<int>, i: int)
    requires fits(width,tuple), 0 <= i < width.len(),
    ensures 0 <= tuple[i] < width[i],
    decreases width.len()
{
    if i < width.len() - 1 {
        digit_range(width.drop_last(),tuple.drop_last(),i);
    }
}

// Only the metadata table has unique names. Two lookups of the same key
// necessarily point to the same table row. Source positions are separate.
proof fn table_binding(
    names: Seq<int>, domains: Seq<int>, width: Seq<int>, rank: int,
    i: int, j: int, key: int,
)
    requires names.len() == domains.len(), names.len() == width.len(),
        unique(names), positive(width), 0 <= rank < cardinal(width),
        0 <= i < names.len(), 0 <= j < names.len(),
        names[i] == key, names[j] == key,
    ensures slot(names,key) == i, slot(names,key) == j,
        domains[slot(names,key)] == domains[i], domains[i] == domains[j],
        0 <= decode(width,rank)[slot(names,key)] < width[i],
        decode(width,rank)[i] == decode(width,rank)[j],
{
    resolve_name(names,i);
    resolve_name(names,j);
    enumerate(width,rank);
    digit_range(width,decode(width,rank),i);
}

// Independent of ID allocation order. A checked two-way dictionary
// preserves the conjunction even when literals collapse upon substitution.
proof fn projected_subset(
    required: ISet<int>, known: ISet<int>, key: spec_fn(int) -> int,
    tuple: spec_fn(int) -> int, body: ISet<int>, facts: ISet<int>,
)
    requires
        forall |t: int| #[trigger] required.contains(t) ==> tuple(key(t)) == t,
        forall |t: int| #[trigger] known.contains(t) ==> tuple(key(t)) == t,
        forall |id: int| #[trigger] body.contains(id)
            == (exists |t:int| #[trigger] required.contains(t) && key(t) == id),
        forall |id: int| #[trigger] facts.contains(id)
            == (exists |t:int| #[trigger] known.contains(t) && key(t) == id),
    ensures required.subset_of(known) == body.subset_of(facts),
{
    if required.subset_of(known) {
        assert forall |id:int| #[trigger] body.contains(id) implies facts.contains(id) by {
            let t = choose |t:int| #[trigger] required.contains(t) && key(t) == id;
            assert(known.contains(t));
            assert(exists |x:int| #[trigger] known.contains(x) && key(x) == id);
        }
    }
    if body.subset_of(facts) {
        assert forall |t:int| #[trigger] required.contains(t) implies known.contains(t) by {
            let id = key(t);
            assert(exists |x:int| #[trigger] required.contains(x) && key(x) == id);
            assert(body.contains(id));
            assert(facts.contains(id));
            let x = choose |x:int| #[trigger] known.contains(x) && key(x) == id;
            assert(tuple(id) == x);
            assert(tuple(id) == t);
        }
    }
}

// A restriction is a required compartment, an access obligation, or a
// forbidden purpose or destination. Union is the restrictive join for
// all four encodings. Classification has its own increasing coordinate.
struct Policy {
    level: u8,
    guards: ISet<int>,
}

spec fn preserves(a: Policy, b: Policy) -> bool {
    a.level <= b.level && a.guards.subset_of(b.guards)
}

spec fn protected(
    edge: spec_fn(int,int) -> bool, policy: spec_fn(int) -> Policy,
) -> bool {
    forall |a:int, b:int| #[trigger] edge(a,b) ==> preserves(policy(a),policy(b))
}

// An operational path may carry both data and control. This proof also
// applies to cyclic field and dispatch graphs without imposing ranks.
proof fn path_obligations(
    edge: spec_fn(int,int) -> bool, policy: spec_fn(int) -> Policy, path: Seq<int>,
)
    requires protected(edge,policy), walk(edge,path),
    ensures preserves(policy(path[0]),policy(path.last())),
    decreases path.len()
{
    if path.len() > 1 {
        let p = path.drop_last();
        path_obligations(edge,policy,p);
        assert(p[0] == path[0]);
        assert(edge(p.last(),path.last()));
        assert(preserves(policy(p.last()),policy(path.last())));
    } else {
        assert(path[0] == path.last());
    }
}

proof fn sink_authority(
    edge: spec_fn(int,int) -> bool, policy: spec_fn(int) -> Policy, path: Seq<int>,
    active: ISet<int>, clearance: u8,
)
    requires protected(edge,policy), walk(edge,path),
        policy(path.last()).guards.subset_of(active),
        policy(path.last()).level <= clearance,
    ensures policy(path[0]).guards.subset_of(active),
        policy(path[0]).level <= clearance,
{
    path_obligations(edge,policy,path);
}
// Distinguish source alternatives even if their logical clauses coincide.
struct Ranks {
    depth: spec_fn(int) -> nat,
    witness: spec_fn(int) -> u16,
}

spec fn at_most(x: nat, id: u16, y: nat, other: u16) -> bool {
    x < y || (x == y && id <= other)
}

#[verifier::opaque]
spec fn canonical(
    base: ISet<int>, known: ISet<int>, enabled: ISet<Rule>, rank: Ranks,
) -> bool {
    // All supports have nonempty bodies. The existential premise in
    // the last condition may be taken to be a maximum-depth premise.
    &&& forall |a:int| #[trigger] base.contains(a)
        ==> (rank.depth)(a) == 0 && (rank.witness)(a) == 0
    &&& forall |a:int| #[trigger] known.contains(a) && !base.contains(a)
        ==> (exists |s:Rule| #[trigger] enabled.contains(s)
            && s.head == a && s.id == (rank.witness)(a)
            && s.body.subset_of(known)
            && forall |p:int| #[trigger] s.body.contains(p)
                ==> (rank.depth)(p) < (rank.depth)(a))
    &&& forall |s:Rule| #[trigger] enabled.contains(s)
        ==> (exists |p:int| #[trigger] s.body.contains(p)
            && at_most((rank.depth)(s.head),(rank.witness)(s.head),
                (rank.depth)(p) + 1,s.id))
}

proof fn bottom_rank(
    base:ISet<int>, known:ISet<int>, enabled:ISet<Rule>, rank:Ranks, a:int,
)
    requires canonical(base,known,enabled,rank), base.contains(a),
    ensures (rank.depth)(a) == 0, (rank.witness)(a) == 0,
{ reveal(canonical); }

proof fn first_support(
    base:ISet<int>, known:ISet<int>, enabled:ISet<Rule>, rank:Ranks, a:int,
) -> (s: Rule)
    requires canonical(base,known,enabled,rank), known.contains(a), !base.contains(a),
    ensures enabled.contains(s), s.head == a, s.id == (rank.witness)(a),
        s.body.subset_of(known),
        forall |p:int| #[trigger] s.body.contains(p) ==> (rank.depth)(p) < (rank.depth)(a),
{
    reveal(canonical);
    choose |s:Rule| #[trigger] enabled.contains(s) && s.head == a
        && s.id == (rank.witness)(a) && s.body.subset_of(known)
        && forall |p:int| #[trigger] s.body.contains(p)
            ==> (rank.depth)(p) < (rank.depth)(a)
}

proof fn maximal_premise(
    base:ISet<int>, known:ISet<int>, enabled:ISet<Rule>, rank:Ranks, s:Rule,
) -> (p: int)
    requires canonical(base,known,enabled,rank), enabled.contains(s),
    ensures s.body.contains(p), at_most((rank.depth)(s.head),(rank.witness)(s.head),
        (rank.depth)(p) + 1,s.id),
{
    reveal(canonical);
    choose |p:int| #[trigger] s.body.contains(p)
        && at_most((rank.depth)(s.head),(rank.witness)(s.head),(rank.depth)(p) + 1,s.id)
}

proof fn compare_rank(
    base: ISet<int>, known: ISet<int>, enabled: ISet<Rule>,
    left: Ranks, right: Ranks, a: int,
)
    requires canonical(base,known,enabled,left), canonical(base,known,enabled,right),
        known.contains(a),
    ensures at_most((left.depth)(a),(left.witness)(a),(right.depth)(a),(right.witness)(a)),
    decreases (right.depth)(a)
{
    if base.contains(a) {
        bottom_rank(base,known,enabled,left,a);
        bottom_rank(base,known,enabled,right,a);
    } else {
        let s = first_support(base,known,enabled,right,a);
        let p = maximal_premise(base,known,enabled,left,s);
        assert(known.contains(p));
        assert((right.depth)(p) < (right.depth)(a));
        compare_rank(base,known,enabled,left,right,p);
        assert((left.depth)(p) <= (right.depth)(p));
    }
}

// This is uniqueness among accepted rankings. Byte-level canonicality,
// identity and extraction of the complete support set are separate checks.
proof fn unique_rank(
    base: ISet<int>, known: ISet<int>, enabled: ISet<Rule>,
    left: Ranks, right: Ranks, a: int,
)
    requires canonical(base,known,enabled,left), canonical(base,known,enabled,right),
        known.contains(a),
    ensures (left.depth)(a) == (right.depth)(a),
        (left.witness)(a) == (right.witness)(a),
{
    compare_rank(base,known,enabled,left,right,a);
    compare_rank(base,known,enabled,right,left,a);
}

// A revision number is a one-based position in one authorized history.
// The recording cut is supplied as its authenticated prefix length.
struct Row {
    from: int,
    until: int,
    replaces: nat,
}

spec fn active(rows: Seq<Row>, cut: int, revision: int, instant: int) -> bool {
    0 < revision <= cut <= rows.len() &&
    rows[revision-1].from <= instant < rows[revision-1].until &&
    forall |i:int| 0 <= i < cut ==> #[trigger] rows[i].replaces != revision
}

proof fn no_resurrection(rows: Seq<Row>, replacement: int, cut: int, instant: int)
    requires 0 < replacement <= cut <= rows.len(),
        0 < rows[replacement-1].replaces < replacement,
    ensures !active(rows,cut,rows[replacement-1].replaces as int,instant),
{
    let old = rows[replacement-1].replaces as int;
    if active(rows,cut,old,instant) {
        assert(rows[replacement-1].replaces != old);
    }
}

proof fn historical_stability(
    rows: Seq<Row>, next: Row, cut:int, revision: int, instant: int,
)
    requires 0 <= cut <= rows.len(),
    ensures active(rows,cut,revision,instant) == active(rows.push(next),cut,revision,instant),
{
    let later = rows.push(next);
    if active(rows,cut,revision,instant) {
        assert forall |i:int| 0 <= i < cut implies #[trigger] later[i].replaces != revision by {
            assert(rows[i].replaces != revision);
        }
    }
    if active(later,cut,revision,instant) {
        assert forall |i:int| 0 <= i < cut implies #[trigger] rows[i].replaces != revision by {
            assert(later[i].replaces != revision);
        }
    }
}

// Write the two positive scales and both offsets over a common positive
// denominator, cancelling it on both sides. A difference uses zero offsets.
// Mathematical integers describe the result of successful exact reductions.
proof fn affine_coordinates(n:int, d:int, a:int, b:int, c:int, e:int)
    requires d > 0, a > 0, c > 0,
    ensures d * c > 0,
        (a*n + b*d) * (d*c) == (c*(a*n + (b-e)*d) + e*(d*c)) * d,
        (c*(a*n + (b-e)*d) + (e-b)*(d*c)) * d == n*(d*c*a),
{
    assert(d*c > 0) by (nonlinear_arith) requires d > 0, c > 0;
    assert((a*n + b*d) * (d*c) == (c*(a*n + (b-e)*d) + e*(d*c)) * d)
        by (nonlinear_arith);
    assert((c*(a*n + (b-e)*d) + (e-b)*(d*c)) * d == n*(d*c*a))
        by (nonlinear_arith);
}
// Snapshot::new rejects duplicate keys, including identical repetitions.
// The model lifts each key to its entire record, preserving alternatives.
spec fn unique_ids(rules: ISet<Rule>) -> bool {
    forall |a:Rule, b:Rule| #[trigger] rules.contains(a) && #[trigger] rules.contains(b)
        && a.id == b.id ==> a == b
}

spec fn keys(records: Set<Rule>) -> Set<u16>
    decreases records.len()
{
    if exists |r:Rule| #[trigger] records.contains(r) {
        let r = choose |r:Rule| #[trigger] records.contains(r);
        keys(records.remove(r)).insert(r.id)
    } else {
        Set::empty()
    }
}

proof fn key_image(records: Set<Rule>, id: u16)
    ensures keys(records).contains(id) ==
        (exists |r:Rule| #[trigger] records.contains(r) && r.id == id),
    decreases records.len()
{
    if exists |r:Rule| #[trigger] records.contains(r) {
        let r = choose |r:Rule| #[trigger] records.contains(r);
        let rest = records.remove(r);
        key_image(rest,id);
        if exists |s:Rule| #[trigger] records.contains(s) && s.id == id {
            let s = choose |s:Rule| #[trigger] records.contains(s) && s.id == id;
            if s != r {
                assert(rest.contains(s));
                assert(keys(rest).contains(id));
            }
        }
        if keys(rest).contains(id) {
            let s = choose |s:Rule| #[trigger] rest.contains(s) && s.id == id;
            assert(records.contains(s));
            assert(exists |t:Rule| #[trigger] records.contains(t) && t.id == id);
        }
    }
}

proof fn pop_one(rules: ISet<Rule>, queue: Set<Rule>, r: Rule)
    requires unique_ids(rules), queue.contains(r),
        forall |s:Rule| #[trigger] queue.contains(s) ==> rules.contains(s),
    ensures keys(queue.remove(r)) =~= keys(queue).remove(r.id),
{
    assert(rules.contains(r));
    let rest = queue.remove(r);
    assert forall |id:u16| #[trigger] keys(rest).contains(id) == keys(queue).remove(r.id).contains(id) by {
        key_image(queue,id);
        key_image(rest,id);
        if keys(rest).contains(id) {
            let s = choose |s:Rule| #[trigger] rest.contains(s) && s.id == id;
            assert(queue.contains(s));
            assert(rules.contains(s));
            assert(s != r);
            assert(s.id != r.id);
            assert(keys(queue).contains(id));
        }
        if keys(queue).contains(id) && id != r.id {
            let s = choose |s:Rule| #[trigger] queue.contains(s) && s.id == id;
            assert(rest.contains(s));
            assert(keys(rest).contains(id));
        }
    }
}

spec fn enabled_rules(domain: Set<Rule>, known: ISet<int>) -> Set<Rule> {
    domain.filter(|r: Rule| r.body.subset_of(known))
}

proof fn alternative_supports(domain: Set<Rule>, known: ISet<int>, a: Rule, b: Rule)
    requires domain.contains(a), domain.contains(b), a.head == b.head,
        a.body == b.body, a.id != b.id, a.body.subset_of(known),
    ensures keys(enabled_rules(domain,known)).contains(a.id),
        keys(enabled_rules(domain,known)).contains(b.id),
        keys(enabled_rules(domain,known).remove(a)).contains(b.id),
{
    let supports = enabled_rules(domain,known);
    assert(supports.contains(a));
    assert(supports.contains(b));
    assert(supports.remove(a).contains(b));
    key_image(supports,a.id);
    key_image(supports,b.id);
    key_image(supports.remove(a),b.id);
}

proof fn same_supports(
    facts:ISet<int>, rules:ISet<Rule>, domain:Set<Rule>, delta: Seq<Rule>, fresh: Seq<Rule>,
)
    requires certified(facts,rules,delta), certified(facts,rules,fresh),
        forall |r:Rule| #[trigger] rules.contains(r) == domain.contains(r),
    ensures keys(enabled_rules(domain,replay(facts,delta))) =~=
        keys(enabled_rules(domain,replay(facts,fresh))),
{
    edit_equivalence(facts,rules,delta,fresh);
}
// A snapshot is lifted from key-value entries after Snapshot::new has
// rejected duplicate keys. Two distinct records cannot resolve at one id.
proof fn pinned_keys(rules:ISet<Rule>, lookup: spec_fn(u16) -> Option<Rule>)
    requires forall |r:Rule| #[trigger] rules.contains(r) ==> lookup(r.id) == Some(r),
    ensures unique_ids(rules),
{
    assert forall |a:Rule, b:Rule| #[trigger] rules.contains(a) && #[trigger] rules.contains(b)
        && a.id == b.id implies a == b by {
        assert(lookup(a.id) == Some(a));
        assert(lookup(b.id) == Some(b));
    }
}

proof fn schedule_keys(queue:Set<Rule>, consumers:Set<Rule>)
    ensures keys(queue.union(consumers)) =~= keys(queue).union(keys(consumers)),
{
    let next = queue.union(consumers);
    assert forall |id:u16| #[trigger] keys(next).contains(id)
        == keys(queue).union(keys(consumers)).contains(id) by {
        key_image(queue,id);
        key_image(consumers,id);
        key_image(next,id);
        if keys(next).contains(id) {
            let r = choose |r:Rule| #[trigger] next.contains(r) && r.id == id;
            assert(queue.contains(r) || consumers.contains(r));
        }
        if keys(queue).contains(id) {
            let r = choose |r:Rule| #[trigger] queue.contains(r) && r.id == id;
            assert(next.contains(r));
        }
        if keys(consumers).contains(id) {
            let r = choose |r:Rule| #[trigger] consumers.contains(r) && r.id == id;
            assert(next.contains(r));
        }
    }
}

// The retained program contains every enabled alternative, not just
// the witnesses selected by the old certificate.
spec fn as_program(domain: Set<Rule>) -> ISet<Rule> {
    ISet::new(|r: Rule| domain.contains(r))
}

// Restricting the snapshot map to the identifiers in Model::supports()
// selects exactly the enabled records. Uniqueness is established by
// pinned_keys for a single-valued, faithful snapshot map.
proof fn support_lookup(domain: Set<Rule>, prior: ISet<int>, r: Rule)
    requires unique_ids(as_program(domain)), domain.contains(r),
    ensures keys(enabled_rules(domain,prior)).contains(r.id)
        == r.body.subset_of(prior),
{
    let active = enabled_rules(domain,prior);
    key_image(active,r.id);
    assert(as_program(domain).contains(r));
    if keys(active).contains(r.id) {
        let s = choose |s:Rule| #[trigger] active.contains(s) && s.id == r.id;
        assert(as_program(domain).contains(s));
        assert(s == r);
    }
    if r.body.subset_of(prior) {
        assert(active.contains(r));
        assert(exists |s:Rule| #[trigger] active.contains(s) && s.id == r.id);
    }
}

// Replay never uses a rule disabled in a model bounding the prefix.
// The same trace is therefore valid in any program retaining all rules
// enabled there. The receiving program may also contain extra rules.
proof fn replay_reindex(
    facts:ISet<int>, source:ISet<Rule>, target:ISet<Rule>,
    trace:Seq<Rule>, ceiling:ISet<int>,
)
    requires valid(facts,source,trace), model(facts,source,ceiling),
        forall |r:Rule| #[trigger] source.contains(r) && r.body.subset_of(ceiling)
            ==> target.contains(r),
    ensures valid(facts,target,trace),
    decreases trace.len()
{
    if trace.len() > 0 {
        let prefix = trace.drop_last();
        let r = trace.last();
        replay_reindex(facts,source,target,prefix,ceiling);
        sound_prefix(facts,source,prefix,ceiling);
        assert(source.contains(r));
        assert(r.body.subset_of(replay(facts,prefix)));
        assert(r.body.subset_of(ceiling));
        assert(target.contains(r));
    }
}

// The old model is still an upper bound after deletion. Consequently
// saturation on its enabled subprogram is saturation on the whole program.
proof fn deletion_lift(
    old:ISet<int>, new:ISet<int>, domain:Set<Rule>, prior:Seq<Rule>, delta:Seq<Rule>,
)
    requires new.subset_of(old), certified(old,as_program(domain),prior),
        certified(new,as_program(enabled_rules(domain,replay(old,prior))),delta),
    ensures certified(new,as_program(domain),delta),
        replay(new,delta).subset_of(replay(old,prior)),
        enabled_rules(enabled_rules(domain,replay(old,prior)),replay(new,delta))
            =~= enabled_rules(domain,replay(new,delta)),
{
    let ceiling = replay(old,prior);
    let known = replay(new,delta);
    let full = as_program(domain);
    let active = enabled_rules(domain,ceiling);
    let restricted = as_program(active);
    assert(new.subset_of(ceiling));
    assert forall |r:Rule| #[trigger] restricted.contains(r)
        implies full.contains(r) by { assert(active.contains(r)); }
    assert(model(new,restricted,ceiling));
    sound_prefix(new,restricted,delta,ceiling);
    replay_reindex(new,restricted,full,delta,ceiling);
    assert forall |r:Rule| #[trigger] full.contains(r) && r.body.subset_of(known)
        implies known.contains(r.head) by {
        assert(r.body.subset_of(ceiling));
        assert(restricted.contains(r));
    }
    assert(model(new,full,known));
    assert forall |r:Rule| #[trigger] enabled_rules(active,known).contains(r)
        == enabled_rules(domain,known).contains(r) by {
        if r.body.subset_of(known) { assert(r.body.subset_of(ceiling)); }
    }
}

// Construct the incremental witness using only previous supports.
// Independently construct a fresh witness over the original program.
proof fn deletion_under(
    old:ISet<int>, new:ISet<int>, domain:Set<Rule>, prior:Seq<Rule>,
    pick:spec_fn(Set<Rule>) -> Rule,
) -> (answer:(Seq<Rule>, Seq<Rule>))
    requires selects(pick), new.subset_of(old), certified(old,as_program(domain),prior),
    ensures certified(new,as_program(domain),answer.0),
        certified(new,as_program(domain),answer.1),
        answer.0.len() <= enabled_rules(domain,replay(old,prior)).len(),
        answer.1.len() <= domain.len(),
        replay(new,answer.0).subset_of(replay(old,prior)),
        replay(new,answer.0) =~= replay(new,answer.1),
        keys(enabled_rules(domain,replay(new,answer.0))) =~=
            keys(enabled_rules(domain,replay(new,answer.1))),
{
    let ceiling = replay(old,prior);
    let full = as_program(domain);
    let active = enabled_rules(domain,ceiling);
    let restricted = as_program(active);
    assert forall |r:Rule| #[trigger] full.contains(r) && r.body.subset_of(ceiling)
        implies restricted.contains(r) by { assert(active.contains(r)); }
    replay_reindex(old,full,restricted,prior,ceiling);
    assert forall |r:Rule| #[trigger] restricted.contains(r)
        implies full.contains(r) by { assert(active.contains(r)); }
    assert(model(old,restricted,ceiling));
    let delta = revised_under(old,new,restricted,prior,active,pick).0;
    deletion_lift(old,new,domain,prior,delta);
    let heads = head_budget(domain);
    assert forall |r:Rule| #[trigger] full.contains(r)
        implies heads.contains(r.head) by { assert(domain.contains(r)); }
    let fresh = complete(new,full,Seq::empty(),heads);
    edit_equivalence(new,full,delta,fresh);
    same_supports(new,full,domain,delta,fresh);
    (delta,fresh)
}


// Constants and bound values are represented by their ranks in the
// ordered members of their own nominal domain. A variable key is a name,
// never a syntactic position. A literal carries its resolved signature.
enum Term {
    Constant(int),
    Variable(int),
}

struct Literal {
    predicate: int,
    positive: bool,
    terms: Seq<Term>,
    signature: Seq<int>,
}

struct Variables {
    names: Seq<int>,
    domains: Seq<int>,
    width: Seq<int>,
    size: spec_fn(int) -> int,
}

// The map is queried by the inverse auditor. The ordered vector is its
// projection onto the sorted variable keys. Neither stores a source rank.
struct Origin {
    clause: int,
    lookup: spec_fn(int) -> Option<int>,
    values: Seq<int>,
}

spec fn binding_check(v:Variables, o:Origin) -> bool {
    &&& unique(v.names)
    &&& positive(v.width)
    &&& v.names.len() == v.domains.len() == v.width.len() == o.values.len()
    &&& forall |p:int| 0 <= p < v.names.len() ==> (
        #[trigger] v.width[p] == (v.size)(v.domains[p])
        && (o.lookup)(v.names[p]) == Some(o.values[p])
        && 0 <= o.values[p] < (v.size)(v.domains[p]))
}

spec fn inspected(v:Variables, l:Literal) -> bool {
    l.terms.len() == l.signature.len() &&
    forall |i:int| 0 <= i < l.terms.len() ==> match #[trigger] l.terms[i] {
        Term::Constant(c) => 0 <= c < (v.size)(l.signature[i]),
        Term::Variable(k) => exists |p:int| 0 <= p < v.names.len()
            && #[trigger] v.names[p] == k && v.domains[p] == l.signature[i],
    }
}

spec fn value(v:Variables, rank:int, term:Term) -> int {
    match term {
        Term::Constant(c) => c,
        Term::Variable(k) => decode(v.width,rank)[slot(v.names,k)],
    }
}

proof fn bounded_digits(width:Seq<int>, digits:Seq<int>)
    requires width.len() == digits.len(),
        forall |i:int| 0 <= i < width.len() ==> 0 <= #[trigger] digits[i] < width[i],
    ensures fits(width,digits),
    decreases width.len()
{
    if width.len() > 0 {
        assert(0 <= digits[width.len()-1] < width[width.len()-1]);
        assert forall |i:int| 0 <= i < width.drop_last().len()
            implies 0 <= #[trigger] digits.drop_last()[i] < width.drop_last()[i] by {
            assert(0 <= digits[i] < width[i]);
        }
        bounded_digits(width.drop_last(),digits.drop_last());
    }
}

proof fn checked_binding(v:Variables, o:Origin)
    requires binding_check(v,o),
    ensures fits(v.width,o.values),
        0 <= number(v.width,o.values) < cardinal(v.width),
        decode(v.width,number(v.width,o.values)) =~= o.values,
{
    assert forall |i:int| 0 <= i < v.width.len()
        implies 0 <= #[trigger] o.values[i] < v.width[i] by {
        assert(v.width[i] == (v.size)(v.domains[i]));
    }
    bounded_digits(v.width,o.values);
    represent(v.width,o.values);
}

// A term is resolved independently by nominal lookup in the audit and by
// the mixed-radix decoder in the source semantics.
spec fn agrees(o:Origin, term:Term, observed:int) -> bool {
    match term {
        Term::Constant(c) => c == observed,
        Term::Variable(k) => (o.lookup)(k) == Some(observed),
    }
}

proof fn typed_substitution(v:Variables, o:Origin, l:Literal, i:int, n:int)
    requires binding_check(v,o), inspected(v,l),
        0 <= i < l.terms.len(), n == number(v.width,o.values),
    ensures 0 <= value(v,n,l.terms[i]) < (v.size)(l.signature[i]),
        forall |x:int| #[trigger] agrees(o,l.terms[i],x) == (x == value(v,n,l.terms[i])),
        match l.terms[i] {
            Term::Constant(c) => value(v,n,l.terms[i]) == c,
            Term::Variable(k) => 0 <= slot(v.names,k) < v.names.len()
                && v.domains[slot(v.names,k)] == l.signature[i],
        },
{
    checked_binding(v,o);
    match l.terms[i] {
        Term::Constant(_) => {},
        Term::Variable(k) => {
            let p = choose |p:int| 0 <= p < v.names.len()
                && #[trigger] v.names[p] == k && v.domains[p] == l.signature[i];
            resolve_name(v.names,p);
            assert(slot(v.names,k) == p);
            assert(v.width[p] == (v.size)(v.domains[p]));
            assert((o.lookup)(k) == Some(o.values[p]));
            assert(value(v,n,l.terms[i]) == o.values[p]);
        },
    }
}

// Both occurrence positions are real indexes in the source. They must be
// different, and can even be argument positions in the same literal.
proof fn repeated_occurrence(
    v:Variables, o:Origin, literals:Seq<Literal>, n:int, k:int,
    a:int, i:int, b:int, j:int,
)
    requires binding_check(v,o), n == number(v.width,o.values),
        0 <= a < literals.len(), 0 <= b < literals.len(), a != b || i != j,
        inspected(v,literals[a]), inspected(v,literals[b]),
        0 <= i < literals[a].terms.len(), 0 <= j < literals[b].terms.len(),
        literals[a].terms[i] == Term::Variable(k),
        literals[b].terms[j] == Term::Variable(k),
    ensures literals[a].signature[i] == literals[b].signature[j],
        value(v,n,literals[a].terms[i]) == value(v,n,literals[b].terms[j]),
        (o.lookup)(k) == Some(value(v,n,literals[a].terms[i])),
        0 <= value(v,n,literals[b].terms[j]) < (v.size)(literals[b].signature[j]),
{
    typed_substitution(v,o,literals[a],i,n);
    typed_substitution(v,o,literals[b],j,n);
    assert(agrees(o,literals[a].terms[i],value(v,n,literals[a].terms[i])));
}

struct Ground {
    predicate: int,
    positive: bool,
    values: Seq<int>,
}

struct Entry {
    atom: int,
    tuple: Ground,
}

struct Dictionary {
    rows: Seq<Ground>,
    index: Seq<Entry>,
}

// BTreeMap iteration yields distinct tuple keys. The audit checks the
// position and dictionary row for every key. Completeness over unused
// predicates is unnecessary for the following per-clause correspondence.
spec fn checked_dictionary(d:Dictionary) -> bool {
    &&& d.rows.len() == d.index.len()
    &&& forall |i:int| 0 <= i < d.index.len()
        ==> #[trigger] d.index[i].atom == i && d.index[i].tuple == d.rows[i]
    &&& forall |i:int,j:int| 0 <= i < d.index.len() && 0 <= j < d.index.len()
        && #[trigger] d.index[i].tuple == #[trigger] d.index[j].tuple ==> i == j
}

spec fn atom_of(d:Dictionary, t:Ground) -> int {
    choose |i:int| 0 <= i < d.index.len() && #[trigger] d.index[i].tuple == t
}

proof fn dictionary_inverse(d:Dictionary, id:int)
    requires checked_dictionary(d), 0 <= id < d.rows.len(),
    ensures atom_of(d,d.rows[id]) == id,
        d.index[atom_of(d,d.rows[id])].atom == id,
{
    let t = d.rows[id];
    assert(d.index[id].atom == id);
    assert(d.index[id].tuple == t);
    assert(exists |i:int| 0 <= i < d.index.len() && #[trigger] d.index[i].tuple == t);
    let p = atom_of(d,t);
    assert(0 <= p < d.index.len() && d.index[p].tuple == t);
    assert(id == p);
}

/// Abstract finite projection. Integers stand for canonical key identities
/// with equality preserved. The adapter must supply both round trips, unique
/// observed keys and complete enumeration, including the empty dictionary.
/// This lemma does not establish those premises for a concrete container.
proof fn projection_injective(
    keys: Seq<int>, forward: Seq<int>, inverse: Seq<int>,
    index: spec_fn(int) -> int, i: int, j: int,
)
    requires
        keys.len() == forward.len(),
        keys.len() == inverse.len(),
        keys.no_duplicates(),
        forall |k: int| 0 <= k < keys.len() ==> (
            0 <= #[trigger] forward[k] < inverse.len() &&
            inverse[forward[k]] == keys[k] && index(keys[k]) == forward[k]),
        forall |k: int| 0 <= k < inverse.len() ==> index(#[trigger] inverse[k]) == k,
        0 <= i < keys.len(), 0 <= j < keys.len(), i != j,
    ensures
        forward[i] != forward[j],
        inverse[i] != inverse[j],
        index(keys[i]) != index(keys[j]),
{
    assert(keys[i] != keys[j]);
    assert(inverse[forward[i]] == keys[i]);
    assert(inverse[forward[j]] == keys[j]);
    assert(index(inverse[i]) == i);
    assert(index(inverse[j]) == j);
}

spec fn resolve(v:Variables, n:int, l:Literal) -> Ground {
    Ground {
        predicate: l.predicate,
        positive: l.positive,
        values: Seq::new(l.terms.len(), |i:int| value(v,n,l.terms[i])),
    }
}

// The inverse audit walks a concrete row and the written terms in lockstep.
// It does not call resolve, atom_of or decode.
#[verifier::opaque]
spec fn matches_row(d:Dictionary, o:Origin, l:Literal, id:int) -> bool {
    &&& 0 <= id < d.rows.len()
    &&& d.rows[id].predicate == l.predicate
    &&& d.rows[id].positive == l.positive
    &&& d.rows[id].values.len() == l.terms.len()
    &&& forall |i:int| 0 <= i < l.terms.len()
        ==> #[trigger] agrees(o,l.terms[i],d.rows[id].values[i])
}

proof fn match_resolution(
    v:Variables, d:Dictionary, o:Origin, n:int, l:Literal, id:int,
)
    requires checked_dictionary(d), binding_check(v,o), inspected(v,l),
        n == number(v.width,o.values), matches_row(d,o,l,id),
    ensures 0 <= id < d.rows.len(), d.rows[id] == resolve(v,n,l),
        atom_of(d,resolve(v,n,l)) == id,
{
    reveal(matches_row);
    let t = resolve(v,n,l);
    assert forall |i:int| 0 <= i < l.terms.len()
        implies #[trigger] d.rows[id].values[i] == t.values[i] by {
        typed_substitution(v,o,l,i,n);
        assert(agrees(o,l.terms[i],d.rows[id].values[i]));
        assert(t.values[i] == value(v,n,l.terms[i]));
    }
    assert(t.values =~= d.rows[id].values);
    assert(t == d.rows[id]);
    dictionary_inverse(d,id);
}

struct Clause {
    name: int,
    head: Literal,
    body: Seq<Literal>,
}

spec fn checked_source(v:Variables, c:Clause) -> bool {
    inspected(v,c.head) && forall |i:int| 0 <= i < c.body.len()
        ==> #[trigger] inspected(v,c.body[i])
}

spec fn instance_check(d:Dictionary, o:Origin, c:Clause, r:Rule) -> bool {
    &&& o.clause == c.name
    &&& matches_row(d,o,c.head,r.head)
    &&& forall |i:int| #![trigger c.body[i]] 0 <= i < c.body.len() ==> (
        exists |id:int| #[trigger] r.body.contains(id)
            && matches_row(d,o,c.body[i],id))
    &&& forall |id:int| #[trigger] r.body.contains(id) ==> (
        exists |i:int| 0 <= i < c.body.len()
            && #[trigger] matches_row(d,o,c.body[i],id))
}


spec fn premise(v:Variables, d:Dictionary, n:int, c:Clause, i:int) -> int {
    atom_of(d,resolve(v,n,c.body[i]))
}

// Forward inclusion also proves existence of each resolved dictionary
// entry. No total dictionary hypothesis on arbitrary Ground values is used.
proof fn audit_premise(
    v:Variables, d:Dictionary, o:Origin, n:int, c:Clause, r:Rule, i:int,
)
    requires checked_dictionary(d), binding_check(v,o), checked_source(v,c),
        n == number(v.width,o.values), instance_check(d,o,c,r), 0 <= i < c.body.len(),
    ensures r.body.contains(premise(v,d,n,c,i)),
        0 <= premise(v,d,n,c,i) < d.rows.len(),
        d.rows[premise(v,d,n,c,i)] == resolve(v,n,c.body[i]),
{
    let l = c.body[i];
    assert(exists |id:int| #[trigger] r.body.contains(id) && matches_row(d,o,l,id));
    let id = choose |id:int| #[trigger] r.body.contains(id) && matches_row(d,o,l,id);
    match_resolution(v,d,o,n,l,id);
}

// The two Rust scans are separate hypotheses in instance_check. The
// semantic image is derived here, including when two premises coalesce.
proof fn exact_body(
    v:Variables, d:Dictionary, o:Origin, n:int, c:Clause, r:Rule, id:int,
)
    requires checked_dictionary(d), binding_check(v,o), checked_source(v,c),
        n == number(v.width,o.values), instance_check(d,o,c,r),
    ensures r.body.contains(id) == (exists |i:int| 0 <= i < c.body.len()
            && #[trigger] premise(v,d,n,c,i) == id),
        r.body.contains(id) ==> 0 <= id < d.rows.len(),
{
    if r.body.contains(id) {
        let i = choose |i:int| 0 <= i < c.body.len()
            && #[trigger] matches_row(d,o,c.body[i],id);
        match_resolution(v,d,o,n,c.body[i],id);
        assert(premise(v,d,n,c,i) == id);
        assert(exists |j:int| 0 <= j < c.body.len() && #[trigger] premise(v,d,n,c,j) == id);
    }
    if exists |i:int| 0 <= i < c.body.len() && #[trigger] premise(v,d,n,c,i) == id {
        let i = choose |i:int| 0 <= i < c.body.len() && #[trigger] premise(v,d,n,c,i) == id;
        audit_premise(v,d,o,n,c,r,i);
    }
}

proof fn audited_instance(
    v:Variables, d:Dictionary, o:Origin, n:int, c:Clause, r:Rule,
)
    requires checked_dictionary(d), binding_check(v,o), checked_source(v,c),
        n == number(v.width,o.values), instance_check(d,o,c,r),
    ensures 0 <= r.head < d.rows.len(), r.head == atom_of(d,resolve(v,n,c.head)),
        d.rows[r.head] == resolve(v,n,c.head),
        d.rows[r.head].positive == c.head.positive,
        d.rows[r.head].predicate == c.head.predicate,
        forall |id:int| #[trigger] r.body.contains(id) == (exists |i:int|
            0 <= i < c.body.len() && #[trigger] premise(v,d,n,c,i) == id),
        forall |i:int| 0 <= i < c.body.len() ==> (
            d.rows[#[trigger] premise(v,d,n,c,i)].positive == c.body[i].positive
            && d.rows[premise(v,d,n,c,i)].predicate == c.body[i].predicate
            && d.rows[premise(v,d,n,c,i)] == resolve(v,n,c.body[i])),
{
    match_resolution(v,d,o,n,c.head,r.head);
    assert forall |id:int| #[trigger] r.body.contains(id) == (exists |i:int|
        0 <= i < c.body.len() && #[trigger] premise(v,d,n,c,i) == id) by {
        exact_body(v,d,o,n,c,r,id);
    }
    assert forall |i:int| 0 <= i < c.body.len()
        implies d.rows[#[trigger] premise(v,d,n,c,i)] == resolve(v,n,c.body[i]) by {
        audit_premise(v,d,o,n,c,r,i);
    }
}

spec fn observed(d:Dictionary, known:ISet<int>, t:Ground) -> bool {
    exists |id:int| #[trigger] known.contains(id) && 0 <= id < d.rows.len() && d.rows[id] == t
}

// Known is any set of atom keys. Semantic presence uses its directly
// decoded rows. No hypothesis that known or the body is an exact image.
proof fn faithful_premises(
    v:Variables, d:Dictionary, o:Origin, n:int, c:Clause, r:Rule, known:ISet<int>,
)
    requires checked_dictionary(d), binding_check(v,o), checked_source(v,c),
        n == number(v.width,o.values), instance_check(d,o,c,r),
    ensures r.body.subset_of(known) == (forall |i:int| 0 <= i < c.body.len()
        ==> #[trigger] observed(d,known,resolve(v,n,c.body[i]))),
{
    if r.body.subset_of(known) {
        assert forall |i:int| 0 <= i < c.body.len()
            implies #[trigger] observed(d,known,resolve(v,n,c.body[i])) by {
            audit_premise(v,d,o,n,c,r,i);
            let id = premise(v,d,n,c,i);
            assert(known.contains(id));
        }
    }
    if forall |i:int| 0 <= i < c.body.len()
        ==> #[trigger] observed(d,known,resolve(v,n,c.body[i])) {
        assert forall |id:int| #[trigger] r.body.contains(id) implies known.contains(id) by {
            exact_body(v,d,o,n,c,r,id);
            let i = choose |i:int| 0 <= i < c.body.len() && #[trigger] premise(v,d,n,c,i) == id;
            let t = resolve(v,n,c.body[i]);
            assert(observed(d,known,t));
            let x = choose |x:int| #[trigger] known.contains(x)
                && 0 <= x < d.rows.len() && d.rows[x] == t;
            dictionary_inverse(d,x);
            assert(atom_of(d,t) == x);
            assert(x == id);
        }
    }
}

// Ordered maps have the same keys for all substitutions. Their value
// vectors compare by the first differing lexical constant rank.
spec fn lex_before(a:Seq<int>, b:Seq<int>) -> bool
    decreases a.len()
{
    a.len() == b.len() && a.len() > 0 && (
        lex_before(a.drop_last(),b.drop_last()) ||
        (a.drop_last() == b.drop_last() && a.last() < b.last())
    )
}

proof fn lex_rank(w:Seq<int>, a:Seq<int>, b:Seq<int>)
    requires fits(w,a), fits(w,b), positive(w), lex_before(a,b),
    ensures number(w,a) < number(w,b),
    decreases w.len()
{
    assert(w.len() > 0);
    let p = w.drop_last();
    let m = w.last();
    let x = number(p,a.drop_last());
    let y = number(p,b.drop_last());
    let i = a.last();
    let j = b.last();
    if lex_before(a.drop_last(),b.drop_last()) {
        lex_rank(p,a.drop_last(),b.drop_last());
        assert(x*m + i < y*m + j) by (nonlinear_arith)
            requires x < y, 0 <= i < m, 0 <= j < m;
    } else {
        assert(x == y);
        assert(i < j);
    }
}

spec fn origin_audit(v:Variables, origins:Seq<Origin>) -> bool {
    &&& positive(v.width)
    &&& origins.len() == cardinal(v.width)
    &&& forall |i:int| 0 <= i < origins.len() ==> #[trigger] binding_check(v,origins[i])
    &&& forall |i:int| 0 < i < origins.len() ==>
        #[trigger] lex_before(origins[i-1].values,origins[i].values)
}

proof fn rank_distance(v:Variables, origins:Seq<Origin>, i:int, j:int)
    requires origin_audit(v,origins), 0 <= i <= j < origins.len(),
    ensures number(v.width,origins[i].values) + j - i <= number(v.width,origins[j].values),
    decreases j-i
{
    if i < j {
        rank_distance(v,origins,i,j-1);
        checked_binding(v,origins[j-1]);
        checked_binding(v,origins[j]);
        assert(lex_before(origins[j-1].values,origins[j].values));
        lex_rank(v.width,origins[j-1].values,origins[j].values);
    }
}

// Strict increase and the exact row count leave no gaps for a missing
// substitution, including for a clause whose variable list is empty.
proof fn exhaustive_origins(v:Variables, origins:Seq<Origin>, n:int)
    requires origin_audit(v,origins), 0 <= n < cardinal(v.width),
    ensures 0 <= n < origins.len(), number(v.width,origins[n].values) == n,
        origins[n].values =~= decode(v.width,n),
{
    let last = origins.len() - 1;
    checked_binding(v,origins[0]);
    checked_binding(v,origins[n]);
    checked_binding(v,origins[last]);
    rank_distance(v,origins,0,n);
    rank_distance(v,origins,n,last);
}

proof fn audited_grounding(
    v:Variables, d:Dictionary, c:Clause, origins:Seq<Origin>, rules:Seq<Rule>,
    offset:nat, n:int, known:ISet<int>,
)
    requires origin_audit(v,origins), checked_source(v,c), checked_dictionary(d),
        origins.len() == rules.len(), 0 <= n < cardinal(v.width),
        forall |i:int| 0 <= i < rules.len() ==> (
            #[trigger] rules[i].id == offset + i && instance_check(d,origins[i],c,rules[i])),
    ensures rules[n].id == offset + n, origins[n].clause == c.name,
        d.rows[rules[n].head] == resolve(v,n,c.head),
        rules[n].head == atom_of(d,resolve(v,n,c.head)),
        forall |id:int| #[trigger] rules[n].body.contains(id) == (exists |i:int|
            0 <= i < c.body.len() && #[trigger] premise(v,d,n,c,i) == id),
        rules[n].body.subset_of(known) == (forall |i:int| 0 <= i < c.body.len()
            ==> #[trigger] observed(d,known,resolve(v,n,c.body[i]))),
{
    exhaustive_origins(v,origins,n);
    assert(rules[n].id == offset + n);
    audited_instance(v,d,origins[n],n,c,rules[n]);
    faithful_premises(v,d,origins[n],n,c,rules[n],known);
}

// Exhibit a real pair of occurrences, independent of any assumptions on an
// input clause. This fails if a future contract imposes argument uniqueness.
proof fn repeated_witness()
{
    let v = Variables {
        names: seq![7int],
        domains: seq![9int],
        width: seq![2int],
        size: |_:int| 2int,
    };
    let o = Origin {
        clause: 1,
        lookup: |key:int| if key == 7 { Some(1int) } else { None },
        values: seq![1int],
    };
    let t = Term::Variable(7);
    let literal = Literal {
        predicate: 1,
        positive: false,
        terms: seq![t,t],
        signature: seq![9int,9int],
    };
    let literals = seq![literal];
    assert(v.width.drop_last().len() == 0);
    assert(positive(v.width.drop_last()));
    assert(positive(v.width));
    assert(v.names[0] == 7 && v.domains[0] == 9);
    assert(v.width[0] == 2 && o.values[0] == 1);
    assert((o.lookup)(7) == Some(1int));
    assert(binding_check(v,o));
    assert forall |i:int| 0 <= i < literal.terms.len() implies (
        match #[trigger] literal.terms[i] {
            Term::Constant(c) => 0 <= c < (v.size)(literal.signature[i]),
            Term::Variable(k) => exists |p:int| 0 <= p < v.names.len()
                && #[trigger] v.names[p] == k && v.domains[p] == literal.signature[i],
        }
    ) by {
        assert(i == 0 || i == 1);
        assert(literal.terms[i] == t && literal.signature[i] == 9);
        assert(exists |p:int| 0 <= p < v.names.len()
            && #[trigger] v.names[p] == 7 && v.domains[p] == literal.signature[i]);
    }
    assert(inspected(v,literal));
    let n = number(v.width,o.values);
    repeated_occurrence(v,o,literals,n,7,0,0,0,1);
    assert(value(v,n,literal.terms[0]) == 1);
    assert(value(v,n,literal.terms[1]) == 1);
}
// Each adjacent pair is a checked positive edge. The sequence contains
// the class label of each endpoint, not the original identity. This proves
// coverage along arbitrary finite paths, not the BFS implementation.
proof fn equality_path(labels:Seq<int>, end:int)
    requires 0 <= end < labels.len(),
        forall |i:int| 0 <= i < end ==> #[trigger] labels[i] == labels[i+1],
    ensures labels[0] == labels[end],
    decreases end,
{
    if end > 0 {
        assert(labels[end-1] == labels[end]);
        equality_path(labels,end-1);
    }
}

// Abstract the canonical comparator by its ranks in the authenticated
// total order. Checking adjacent strict increase suffices for every pair
// of local positions, including nonadjacent parallel edge identifiers.
proof fn equality_order(ranks:Seq<int>, first:int, last:int)
    requires 0 <= first < last < ranks.len(),
        forall |i:int| 0 <= i < last ==> #[trigger] ranks[i] < ranks[i+1],
    ensures ranks[first] < ranks[last],
    decreases last-first,
{
    assert(ranks[last-1] < ranks[last]);
    if first < last-1 {
        equality_order(ranks,first,last-1);
    }
}
// Premises of retained canonical witnesses descend in the predecessor's
// checked ranks. No condition on unrelated alternative origins is needed.
spec fn anchored(facts:ISet<int>, rules:ISet<Rule>, kept:ISet<int>,
    depth:spec_fn(int) -> nat, witness:spec_fn(int) -> Rule) -> bool {
    forall |x:int| #[trigger] kept.contains(x) && !facts.contains(x) ==>
        rules.contains(witness(x)) && witness(x).head == x &&
        (forall |y:int| #[trigger] witness(x).body.contains(y) ==>
            kept.contains(y) && depth(y) < depth(x))
}

proof fn survivor_sound(facts:ISet<int>, rules:ISet<Rule>, kept:ISet<int>,
    depth:spec_fn(int) -> nat, witness:spec_fn(int) -> Rule, m:ISet<int>, x:int)
    requires anchored(facts,rules,kept,depth,witness),
        model(facts,rules,m), kept.contains(x),
    ensures m.contains(x),
    decreases depth(x),
{
    if !facts.contains(x) {
        let r = witness(x);
        assert(rules.contains(r));
        assert forall |y:int| #[trigger] r.body.contains(y) implies m.contains(y) by {
            survivor_sound(facts,rules,kept,depth,witness,m,y);
        }
        assert(r.body.subset_of(m));
    }
}

// If the old model covers S and every enabled origin with premises in S
// has its head in S, the empty fresh frontier certifies the least model.
proof fn empty_frontier(facts:ISet<int>, rules:ISet<Rule>, kept:ISet<int>,
    depth:spec_fn(int) -> nat, witness:spec_fn(int) -> Rule, old:ISet<int>, m:ISet<int>)
    requires anchored(facts,rules,kept,depth,witness), model(facts,rules,m),
        facts.subset_of(kept), kept.subset_of(old),
        forall |r:Rule| #[trigger] rules.contains(r) && r.body.subset_of(old)
            && r.body.subset_of(kept) ==> kept.contains(r.head),
    ensures model(facts,rules,kept), kept.subset_of(m),
{
    assert forall |x:int| #[trigger] kept.contains(x) implies m.contains(x) by {
        survivor_sound(facts,rules,kept,depth,witness,m,x);
    }
    assert forall |r:Rule| #[trigger] rules.contains(r) && r.body.subset_of(kept)
        implies kept.contains(r.head) by {
        assert(r.body.subset_of(old));
    }
}

// Compare signed tuples and enabled substitutions independently. Ranks
// represent the checked total order of each typed set. The caller must
// establish the dictionary and schema correspondence before comparison.
proof fn mapping_correspondence(source:Seq<int>, target:Seq<int>, query:int)
    requires source.len() == target.len(),
        forall |i:int| 0 <= i < source.len() ==> #[trigger] source[i] == target[i],
        forall |i:int| 0 <= i < source.len()-1 ==> #[trigger] source[i] < source[i+1],
    ensures source.contains(query) == target.contains(query),
        forall |i:int,j:int| 0 <= i < j < source.len() ==>
            #[trigger] source[i] < #[trigger] source[j] && target[i] < target[j],
{
    assert(source =~= target);
    assert forall |i:int,j:int| 0 <= i < j < source.len() implies
        #[trigger] source[i] < #[trigger] source[j] && target[i] < target[j] by {
        equality_order(source,i,j);
    }
}
} // verus!
