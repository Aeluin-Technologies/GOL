//! Scientific publication over the effective action graph and immutable plans.

use super::{Policy, no_operational_cycle, ordered, protected, sink_authority, walk};
use vstd::iset::ISet;
use vstd::prelude::*;

#[path = "../src/scientific_kernel.rs"]
mod scientific_kernel;

#[verus_verify]
fn prospective_limits(
    remaining: usize, depth: usize, limit: usize, width: usize, cap: usize,
    seen: bool, converged: bool,
) {
    if scientific_kernel::permits_revision(remaining, depth, limit, width, cap, seen, converged) {
        let next = remaining - 1;
        proof! {
            assert(next < remaining && depth <= limit && width <= cap && !seen && !converged);
        }
    }
}

#[verus_verify]
fn generation_safety(
    current: u64, base: u64, qualified: bool, approved: bool, matches: bool,
) {
    if scientific_kernel::publishable(current, base, qualified, approved, matches) {
        let next = current + 1;
        proof! {
            assert(next == base + 1 && qualified && approved && matches);
        }
    }
}

#[verus_verify]
fn point_safety(granted: bool, target: bool, unique: bool) {
    let ok = scientific_kernel::permits_point(granted, target, unique);
    proof! {
        assert(ok ==> granted && target && unique);
    }
}

#[verus_verify]
fn withdrawal_safety(removed: bool, ancestor: bool) {
    let dirty = scientific_kernel::invalidated(removed, ancestor);
    proof! {
        assert(!dirty == (!removed && !ancestor));
    }
}

verus! {

type Edge = spec_fn(int,int) -> bool;

// A record represents a replacement. Identity includes the owning plugin.
struct Write {
    author: int,
    point: int,
    output: int,
}

struct Plan {
    edge: Edge,
    rank: spec_fn(int) -> int,
    policy: spec_fn(int) -> Policy,
    writes: Seq<Write>,
    grants: spec_fn(int) -> ISet<int>,
    targets: spec_fn(int) -> int,
    pin: int,
}

spec fn valid_writes(p: Plan) -> bool {
    forall |i:int| 0 <= i < p.writes.len() ==> {
        let w = #[trigger] p.writes[i];
        (p.grants)(w.point).contains(w.author)
        && (p.targets)(w.point) == w.output
        && (forall |j:int| #![trigger p.writes[j]] 0 <= j < i ==> p.writes[j].output != w.output)
    }
}

struct Generation {
    number: u64,
    plan: Plan,
}

struct Proposal {
    base: u64,
    plan: Plan,
    qualification: Option<int>,
    approval: Option<int>,
}

spec fn accepted(g: Generation, c: Proposal) -> bool {
    ordered(c.plan.edge,c.plan.rank)
    && protected(c.plan.edge,c.plan.policy)
    && valid_writes(c.plan)
    && g.number == c.base && g.number < u64::MAX
    && c.qualification == Some(c.plan.pin)
    && c.approval == Some(c.plan.pin)
}

// Defined for a completed local decision. The host serializes compare and publish.
spec fn commit(g: Generation, c: Proposal) -> Generation {
    if accepted(g,c) {
        Generation { number: (g.number + 1) as u64, plan: c.plan }
    } else {
        g
    }
}

proof fn rejected_unchanged(g: Generation, c: Proposal)
    requires !accepted(g,c),
    ensures commit(g,c) == g,
{}

proof fn cyclic_rejection(g: Generation, c: Proposal, path: Seq<int>)
    requires walk(c.plan.edge,path), path.len() > 1, path[0] == path.last(),
    ensures !accepted(g,c), commit(g,c) == g,
{
    if accepted(g,c) {
        no_operational_cycle(c.plan.edge,c.plan.rank,path);
    }
    rejected_unchanged(g,c);
}

proof fn approved_execution(g: Generation, c: Proposal, request: int)
    requires accepted(g,c), request == commit(g,c).plan.pin,
    ensures
        commit(g,c).number == c.base + 1,
        c.approval == Some(request), c.qualification == Some(request),
        commit(g,c).plan == c.plan,
{}

// Two selected replacements from different authors write distinct
// targets. Their respective input actions remain independent.
proof fn reciprocal_witness()
    ensures exists |g: Generation, c: Proposal| #[trigger] accepted(g,c)
        && c.plan.writes.len() == 2 && commit(g,c).number == 1
        && (c.plan.edge)(0,1) && (c.plan.edge)(2,3),
{
    let x = Write { author: 1, point: 7, output: 10 };
    let y = Write { author: 0, point: 8, output: 11 };
    let plan = Plan {
        edge: |a:int,b:int| (a == 0 && b == 1) || (a == 2 && b == 3),
        rank: |a:int| a,
        policy: |a:int| Policy { level: 0, guards: ISet::empty() },
        writes: seq![x,y],
        grants: |p:int| if p == 7 { ISet::empty().insert(1) } else { ISet::empty().insert(0) },
        targets: |p:int| p + 3,
        pin: 42,
    };
    let g = Generation { number: 0, plan: Plan { pin: 41, writes: Seq::empty(), ..plan } };
    let c = Proposal { base: 0, plan, approval: Some(42), qualification: Some(42) };
    assert(valid_writes(plan));
    assert(accepted(g,c));
    assert(commit(g,c).number == 1);
}

proof fn stale_after_commit(g: Generation, c: Proposal, concurrent: Proposal)
    requires accepted(g,c), concurrent.base == c.base,
    ensures !accepted(commit(g,c),concurrent),
        commit(commit(g,c),concurrent) == commit(g,c),
{}

proof fn authorized_writes(g: Generation, c: Proposal, i: int, j: int)
    requires accepted(g,c), 0 <= i < c.plan.writes.len(), 0 <= j < c.plan.writes.len(),
    ensures ({
        let p = commit(g,c).plan;
        let w = p.writes[i];
        (p.grants)(w.point).contains(w.author) && (p.targets)(w.point) == w.output
        && (p.writes[j].output == w.output ==> i == j)
    }),
{
    let p = c.plan;
    let a = p.writes[i];
    let b = p.writes[j];
    if i < j {
        assert(a.output != b.output);
    }
}

proof fn inherited_authority(
    g: Generation, c: Proposal, path: Seq<int>, live: ISet<int>, clearance: u8,
)
    requires
        accepted(g,c), walk(c.plan.edge,path),
        (c.plan.policy)(path.last()).guards.subset_of(live),
        (c.plan.policy)(path.last()).level <= clearance,
    ensures
        (commit(g,c).plan.policy)(path[0]).guards.subset_of(live),
        (commit(g,c).plan.policy)(path[0]).level <= clearance,
        path.len() > 1 ==> path[0] != path.last(),
{
    sink_authority(c.plan.edge,c.plan.policy,path,live,clearance);
    if path.len() > 1 {
        no_operational_cycle(c.plan.edge,c.plan.rank,path);
    }
}

// impact visits actions in the certified order. A dirty predecessor is
// necessarily present before its consumer. Each row has one decision.
spec fn scanned(edge: Edge, direct: ISet<int>, affected: ISet<int>) -> bool {
    forall |b:int| #[trigger] affected.contains(b) == (
        direct.contains(b)
        || exists |a:int| #[trigger] edge(a,b) && affected.contains(a)
    )
}

proof fn withdrawal_closure(
    edge: Edge, direct: ISet<int>, affected: ISet<int>, path: Seq<int>,
)
    requires scanned(edge,direct,affected), walk(edge,path), direct.contains(path[0]),
    ensures affected.contains(path.last()),
    decreases path.len()
{
    if path.len() > 1 {
        let p = path.drop_last();
        assert(p[0] == path[0]);
        withdrawal_closure(edge,direct,affected,p);
        assert(edge(p.last(),path.last()));
    } else {
        assert(path[0] == path.last());
    }
}

// Conversely, every affected action belongs to any forward-closed
// superset of the directly touched actions. Nonnegative ranks exclude
// infinite backward chains of spurious justifications.
proof fn withdrawal_minimal(
    edge: Edge, rank: spec_fn(int) -> int, direct: ISet<int>, affected: ISet<int>,
    closed: ISet<int>, node: int,
)
    requires
        scanned(edge,direct,affected), ordered(edge,rank),
        forall |a:int| #[trigger] rank(a) >= 0,
        direct.subset_of(closed), affected.contains(node),
        forall |a:int,b:int| #[trigger] edge(a,b) && closed.contains(a) ==> closed.contains(b),
    ensures closed.contains(node),
    decreases rank(node)
{
    if !direct.contains(node) {
        let parent = choose |a:int| #[trigger] edge(a,node) && affected.contains(a);
        withdrawal_minimal(edge,rank,direct,affected,closed,parent);
    }
}

// Each accepted proposal atomically records its semantic key and spends fuel.
// Earlier keys remain present even when the corresponding plans are retired.
struct Budget {
    fuel: nat,
    seen: ISet<int>,
    depth_limit: nat,
    width_limit: nat,
}

struct Attempt {
    key: int,
    depth: nat,
    width: nat,
    converged: bool,
}

spec fn spend(b: Budget, a: Attempt) -> Budget {
    Budget {
        fuel: (b.fuel - 1) as nat,
        seen: b.seen.insert(a.key),
        ..b
    }
}

spec fn trace(b: Budget, attempts: Seq<Attempt>) -> bool
    decreases attempts.len()
{
    attempts.len() == 0 || {
        let a = attempts[0];
        b.fuel > 0 && !b.seen.contains(a.key) && !a.converged
        && a.depth <= b.depth_limit && a.width <= b.width_limit
        && trace(spend(b,a),attempts.drop_first())
    }
}

proof fn finite_revisions(b: Budget, attempts: Seq<Attempt>)
    requires trace(b,attempts),
    ensures
        attempts.len() <= b.fuel,
        forall |i:int| 0 <= i < attempts.len() ==> {
            let a = #[trigger] attempts[i];
            !b.seen.contains(a.key) && !a.converged
            && a.depth <= b.depth_limit && a.width <= b.width_limit
        },
        forall |i:int,j:int| 0 <= i < j < attempts.len() ==>
            (#[trigger] attempts[i]).key != (#[trigger] attempts[j]).key,
    decreases attempts.len()
{
    if attempts.len() > 0 {
        let tail = attempts.drop_first();
        let next = spend(b,attempts[0]);
        finite_revisions(next,tail);
        assert forall |i:int| 0 < i < attempts.len() implies
            #[trigger] attempts[i] == tail[i-1] by {}
    }
}

} // verus!
