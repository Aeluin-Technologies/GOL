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

verus! {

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
    assert forall |r: Rule| #[trigger] rules.contains(r)
        implies (r.body.subset_of(extended) ==> extended.contains(r.head)) by {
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

} // verus!
