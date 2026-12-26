//! Finite certificate replay, overdeletion and integer port compatibility.

use vstd::prelude::*;
use vstd::iset::ISet;

#[path = "../src/knowledge_kernel.rs"]
mod kernel;

fn main() {}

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

verus! {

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

// Lexicographic progress under any choice among pending keys. A successful
// pop consumes a distinct head. Otherwise the pending set strictly shrinks.
proof fn finish(
    facts: ISet<int>, rules: ISet<Rule>, trace: Seq<Rule>, fuel: Set<int>,
    pending: Set<Rule>, index: spec_fn(int) -> Set<Rule>,
) -> (out: Seq<Rule>)
    requires valid(facts,rules,trace), covers_missing(rules,replay(facts,trace),fuel),
        indexed(rules,index), ready(rules,replay(facts,trace),pending),
    ensures certified(facts,rules,out), out.len() <= trace.len() + fuel.len(),
    decreases fuel.len(), pending.len()
{
    let known = replay(facts,trace);
    facts_present(facts,trace);
    if exists |r: Rule| #[trigger] pending.contains(r) {
        let r = choose |r: Rule| #[trigger] pending.contains(r);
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
            finish(facts,rules,trace.push(r),left,dirty,index)
        } else {
            assert forall |other: Rule| #[trigger] rules.contains(other)
                && other.body.subset_of(known) && !known.contains(other.head)
                implies rest.contains(other) by {
                assert(pending.contains(other));
                assert(other != r);
            }
            assert(ready(rules,known,rest));
            finish(facts,rules,trace,fuel,rest,index)
        }
    } else {
        assert(model(facts,rules,known));
        trace
    }
}

} // verus!
